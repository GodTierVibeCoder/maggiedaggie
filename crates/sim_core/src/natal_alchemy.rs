//! V3.9 Emergent Property-Driven Alchemy, Custom Quenching, Dantian Natal Treasures (*Benming Fabao*),
//! Embodied Artifact Spirits, Memory-Keeping Corpse Puppets, Hundred-Venom *Gu* Jars, Banquets & Zither/Calligraphy.

use crate::components::{Body, Cultivation, DirectPlayerControl, DisplayName, Health, Inventory, ItemInstance, ItemKind, Qi};
use crate::grid::{Direction, Tile, TileMap};
use crate::persona_stats::{PersonaStats, adjust_sanity};
use crate::sim::Simulation;
use crate::social::Reputation;
use crate::surfaces::{SurfaceKind, place_surface};
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::world_history::ItemHistory;
use crate::world_sim::WorldState;
use bevy_ecs::prelude::{Resource, World};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CauldronFire {
    GentleSimmer,
    SteadyFlame,
    FierceYangFire,
    HeavenlyOverdrive,
}

impl CauldronFire {
    pub const fn heat(self) -> i32 {
        match self {
            Self::GentleSimmer => 30,
            Self::SteadyFlame => 58,
            Self::FierceYangFire => 82,
            Self::HeavenlyOverdrive => 100,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuenchMedium {
    SpiritSpringQuench,
    YaoBloodQuench,
    TribulationLightningQuench,
}

impl QuenchMedium {
    pub const fn label(self) -> &'static str {
        match self {
            Self::SpiritSpringQuench => "Cold Spirit-Spring Water",
            Self::YaoBloodQuench => "Boiling Yao-Beast Blood",
            Self::TribulationLightningQuench => "Captured Sky-Tribulation Lightning",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NatalFabao {
    pub bound_name: String,
    pub evolution_tier: u8,
    pub dantian_nourishment: i32,
    pub spirit_name: String,
    pub spirit_loyalty: i32,
    pub phantom_avatar_active: bool,
    pub shattered: bool,
    pub rogue_masterless: bool,
}

impl Default for NatalFabao {
    fn default() -> Self {
        Self {
            bound_name: "Unforged Dantian Embryo".to_string(),
            evolution_tier: 0,
            dantian_nourishment: 0,
            spirit_name: "Dormant Sword-Spirit".to_string(),
            spirit_loyalty: 75,
            phantom_avatar_active: false,
            shattered: false,
            rogue_masterless: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryPuppetRecord {
    pub original_name: String,
    pub retained_technique: String,
    pub haunting_memory: String,
    pub combat_power: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NatalAlchemyAction {
    BrewEmergentCauldron(CauldronFire),
    CustomQuenchGear(QuenchMedium),
    ForgeOrNurtureNatalFabao,
    ProjectArtifactSpiritAvatar,
    TriggerRogueOrShatterTest,
    RefineMemoryCorpsePuppet,
    CultivateHundredVenomGu,
    CookYaoHotpotAndWine,
    HostSectBanquet(bool),
    PlayZitherAndCalligraphy(bool),
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Resource, Serialize, Deserialize)]
#[serde(default)]
pub struct NatalAlchemyState {
    pub natal: NatalFabao,
    pub puppets: Vec<MemoryPuppetRecord>,
    pub gu_rank: u8,
    pub buried_wines: u16,
    pub last_cauldron_brew: Option<String>,
    pub cauldron_explosions: u16,
    pub banquets_hosted: u16,
    pub sonic_zither_aura: u16,
    pub calligraphy_harmony_pct: i32,
}

/// Dantian *Benming Fabao*, Embodied Artifact Avatar & Zither/Gu combat `(dmg_bonus, armor_bonus)`.
pub fn natal_fabao_combat_bonus(world: &World, actor: bevy_ecs::prelude::Entity) -> (i32, i32) {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return (0, 0);
    }
    let Some(na) = world.get_resource::<NatalAlchemyState>() else {
        return (0, 0);
    };
    let mut dmg = 0i32;
    let mut arm = 0i32;
    if !na.natal.shattered && !na.natal.rogue_masterless && na.natal.evolution_tier > 0 {
        dmg += na.natal.evolution_tier as i32 * 3;
        arm += na.natal.evolution_tier as i32 * 2;
        if na.natal.phantom_avatar_active {
            dmg += 4;
        }
    }
    dmg += na.gu_rank as i32 * 2;
    dmg += na.puppets.iter().map(|p| p.combat_power / 3).sum::<i32>().min(8);
    if na.sonic_zither_aura > 0 {
        dmg += 3;
    }
    (dmg, arm)
}

impl Simulation {
    pub fn natal_alchemy(&self) -> &NatalAlchemyState {
        self.world().resource::<NatalAlchemyState>()
    }

    pub fn natal_alchemy_action(&mut self, act: NatalAlchemyAction) -> Result<String, String> {
        self.natal_alchemy_action_inner(act, true)
    }

    pub(crate) fn natal_alchemy_action_inner(&mut self, act: NatalAlchemyAction, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
        let ppos = self.player_pos().ok_or("Nowhere to stand.")?;
        let player_name = self
            .world()
            .get::<DisplayName>(player)
            .map_or_else(|| "Cultivator".to_string(), |n| n.0.clone());
        let realm_order = self
            .world()
            .get::<Cultivation>(player)
            .and_then(|c| self.content().realms.get(&c.realm))
            .map_or(0, |r| r.order);

        let msg = match act {
            NatalAlchemyAction::BrewEmergentCauldron(fire) => {
                // Require a real unlocked herb or beast core reagent in inventory.
                let used_reagent = {
                    let w = self.world();
                    let inv = w.get::<Inventory>(player).map(|i| i.items.clone()).unwrap_or_default();
                    let found = inv.into_iter().find(|e| {
                        !crate::storage_stacking::item_locked(w, *e)
                            && w.get::<ItemKind>(*e).is_some_and(|k| {
                                matches!(
                                    k.0.as_str(),
                                    "lingzhi"
                                        | "beast_core"
                                        | "bloodline_essence"
                                        | "harvested_golden_core"
                                        | "blood_ginseng"
                                        | "frost_lotus"
                                        | "thousand_year_lotus"
                                        | "golden_mutant_spirit_herb"
                                        | "dried_spirit_herb"
                                )
                            })
                    });
                    let Some(ie) = found else {
                        return Err("Carry an unlocked alchemical herb, lingzhi, or beast core to brew in the cauldron.".to_string());
                    };
                    let k = w.get::<ItemKind>(ie).map_or_else(|| "lingzhi".to_string(), |ik| ik.0.clone());
                    if let Some(mut inv_mut) = self.world_mut().get_mut::<Inventory>(player) {
                        inv_mut.items.retain(|x| *x != ie);
                    }
                    self.world_mut().despawn(ie);
                    k
                };
                if fire.heat() >= 95 {
                    // Roof-shattering cauldron explosion + hallucinogenic slag!
                    let blast_dir = Direction::N;
                    let wpos = ppos.step(blast_dir);
                    if self.world().resource::<TileMap>().in_bounds(wpos)
                        && self.world().resource::<TileMap>().get(wpos) == Tile::Wall
                        && wpos.x > 0
                        && wpos.y > 0
                    {
                        self.world_mut().resource_mut::<TileMap>().set(wpos, Tile::Floor);
                    }
                    place_surface(self.world_mut(), ppos.step(Direction::E), SurfaceKind::Fire, Some(5));
                    if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                        h.current = (h.current - 5).max(1);
                    }
                    crate::tutorial::safe_practice_guard_hazard(
                        self.world_mut(),
                        player,
                        "Overheated Cauldron overdrive blast",
                    );
                    adjust_sanity(self.world_mut(), player, -28, "cauldron explosion");
                    // Environmental Cataclysm blast (pierces even 3+ realm Weiya!).
                    let blast_victims: Vec<(bevy_ecs::entity::Entity, crate::grid::GridPos, i32)> = {
                        let mut q = self
                            .world_mut()
                            .query_filtered::<(bevy_ecs::entity::Entity, &crate::grid::GridPos, &Health), bevy_ecs::query::Without<crate::components::Dead>>();
                        q.iter(self.world())
                            .filter(|(e, gp, _)| *e != player && gp.chebyshev(ppos) <= 3)
                            .map(|(e, gp, h)| (e, *gp, h.max))
                            .collect()
                    };
                    for (ve, vpos, vmax) in blast_victims {
                        let b_dmg = (140 + vmax / 5).max(140);
                        if let Some(mut q) = self.world_mut().get_resource_mut::<crate::scene_popups::ScenePopupQueue>() {
                            q.push_floating(vpos, format!("-{b_dmg} (Cauldron Blast!)"), "pierce");
                        }
                        self.world_mut()
                            .resource_mut::<crate::events::EventQueue>()
                            .push(crate::events::SimEvent::Damage {
                                target: ve,
                                source: None,
                                amount: b_dmg,
                            });
                    }
                    let slag = self.spawn_item("hallucinogenic_pill_slag", ppos).map_err(|e| format!("{e}"))?;
                    self.world_mut().entity_mut(slag).remove::<crate::grid::GridPos>();
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(slag);
                    }
                    {
                        let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                        na.cauldron_explosions += 1;
                        na.last_cauldron_brew = Some(format!("EXPLODED ({used_reagent} -> Hallucinogenic Slag!)"));
                    }
                    format!("BOOM! Overheated furnace exploded ({} blew the roof off, yielding Hallucinogenic Cauldron Slag & stinging soot!)", used_reagent)
                } else {
                    let potion_id = if used_reagent == "beast_core" || fire == CauldronFire::FierceYangFire {
                        "heaven_opening_pill"
                    } else {
                        "qi_gathering_pill"
                    };
                    let item = self.spawn_item(potion_id, ppos).map_err(|e| format!("{e}"))?;
                    self.world_mut().entity_mut(item).remove::<crate::grid::GridPos>();
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(item);
                    }
                    let summary = format!("Emergent {potion_id} brewed from {used_reagent} at heat {}", fire.heat());
                    self.world_mut().resource_mut::<NatalAlchemyState>().last_cauldron_brew = Some(summary.clone());
                    format!("{summary} -> added cleanly to pack!")
                }
            }
            NatalAlchemyAction::CustomQuenchGear(medium) => {
                let target_eq = self
                    .world()
                    .get::<Body>(player)
                    .and_then(|b| b.equipped().next())
                    .or_else(|| self.world().get::<Inventory>(player).and_then(|i| i.items.first().copied()))
                    .ok_or("Equip or carry a weapon or relic to quench!")?;
                let year = self.world_state().history.current_year;
                let era = self.world_state().history.active_era_name().to_string();
                if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(target_eq) {
                    inst.refinement = (inst.refinement + 1).min(9);
                    let h = inst.history.get_or_insert_with(|| ItemHistory {
                        artifact_title: Some(format!("{player_name}'s Quenched Edge")),
                        creator: player_name.clone(),
                        forged_year: year,
                        era_name: era,
                        past_owners: vec![player_name.clone()],
                        notable_kills: Vec::new(),
                        provenance_events: Vec::new(),
                    });
                    h.provenance_events.push(format!("Quenched in {} (Day {day})", medium.label()));
                }
                format!("Quenched gear inside {} (+1 Refinement & ItemHistory provenance recorded)!", medium.label())
            }
            NatalAlchemyAction::ForgeOrNurtureNatalFabao => {
                let tixiu_tier = self.world().resource::<crate::ascension_paths::AscensionPathsState>().tixiu.realm.tier();
                let target_tier = ((realm_order as u8).max(tixiu_tier) + 1).clamp(1, 9);
                let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                if na.natal.shattered {
                    na.natal.shattered = false;
                    na.natal.rogue_masterless = false;
                    na.natal.evolution_tier = 1;
                    na.natal.dantian_nourishment = 20;
                    "Reforged your shattered Natal Treasure embryo inside the Lower Dantian (Tier 1)!".to_string()
                } else {
                    if na.natal.evolution_tier == 0 {
                        na.natal.bound_name = format!("{player_name}'s Nine-Dragon Natal Sword");
                        na.natal.spirit_name = "Qingluan Artifact Spirit".to_string();
                    }
                    na.natal.dantian_nourishment += 25;
                    na.natal.evolution_tier = na.natal.evolution_tier.max(target_tier).min(9);
                    na.natal.rogue_masterless = false;
                    format!(
                        "Nurtured [{}] in Dantian Qi -> Evolution Tier {}/9 (Nourishment {}, Spirit: {})!",
                        na.natal.bound_name, na.natal.evolution_tier, na.natal.dantian_nourishment, na.natal.spirit_name
                    )
                }
            }
            NatalAlchemyAction::ProjectArtifactSpiritAvatar => {
                let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                if na.natal.evolution_tier == 0 || na.natal.shattered {
                    return Err("Nurture your Natal Treasure (Benming Fabao) inside your Dantian first!".to_string());
                }
                if na.natal.rogue_masterless {
                    na.natal.rogue_masterless = false;
                    na.natal.spirit_loyalty = 75;
                    "Re-tamed your rogue Embodied Artifact Spirit back into your Natal Seal!".to_string()
                } else {
                    na.natal.phantom_avatar_active = !na.natal.phantom_avatar_active;
                    if na.natal.phantom_avatar_active {
                        format!("Embodied Spirit [{}] manifests a luminous phantom avatar beside you (+4 strike)!", na.natal.spirit_name)
                    } else {
                        format!("[{}] returned quietly into your Lower Dantian.", na.natal.spirit_name)
                    }
                }
            }
            NatalAlchemyAction::TriggerRogueOrShatterTest => {
                let was_rogue = {
                    let na = self.world().resource::<NatalAlchemyState>();
                    if na.natal.evolution_tier == 0 {
                        return Err("Forge a Natal Treasure first.".to_string());
                    }
                    na.natal.rogue_masterless
                };
                if !was_rogue {
                    let sname = {
                        let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                        na.natal.rogue_masterless = true;
                        na.natal.phantom_avatar_active = false;
                        na.natal.spirit_loyalty = 0;
                        na.natal.spirit_name.clone()
                    };
                    format!("WARNING: Embodied Spirit [{sname}] severed loyalty and went rogue!")
                } else {
                    let bname = {
                        let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                        na.natal.shattered = true;
                        na.natal.rogue_masterless = false;
                        na.natal.bound_name.clone()
                    };
                    if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                        h.current = (h.current * 65 / 100).max(1);
                    }
                    if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                        q.current /= 2;
                    }
                    format!("CRACK! [{bname}] shattered — severe Dantian Backlash wounds your vitality and Qi!")
                }
            }
            NatalAlchemyAction::RefineMemoryCorpsePuppet => {
                let nem_info = self
                    .world()
                    .resource::<crate::nemesis::NemesisBoard>()
                    .ranked()
                    .into_iter()
                    .next()
                    .map(|n| (n.name.clone(), n.adapted_element.clone().unwrap_or_else(|| "Iron Sabre Cleave".to_string())))
                    .unwrap_or_else(|| ("Fallen Bandit Captain".to_string(), "Blood-Wind Cleave".to_string()));
                let rec = MemoryPuppetRecord {
                    original_name: nem_info.0.clone(),
                    retained_technique: nem_info.1.clone(),
                    haunting_memory: format!("Whispering unfinished vows from Day {day}..."),
                    combat_power: 12,
                };
                self.world_mut().resource_mut::<NatalAlchemyState>().puppets.push(rec);
                format!("Refined Memory-Keeping Corpse Puppet of [{}] retaining [{}] & haunting echoes!", nem_info.0, nem_info.1)
            }
            NatalAlchemyAction::CultivateHundredVenomGu => {
                let new_rank = {
                    let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                    if na.gu_rank < 5 {
                        na.gu_rank += 1;
                    }
                    na.gu_rank
                };
                format!("Uncapped the Hundred-Venom Gu Refining Jar — Sovereign Gu King ascended to Rank {new_rank}/5!")
            }
            NatalAlchemyAction::CookYaoHotpotAndWine => {
                let wine = self.spawn_item("aged_spirit_wine", ppos).map_err(|e| format!("{e}"))?;
                self.world_mut().entity_mut(wine).remove::<crate::grid::GridPos>();
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.push(wine);
                }
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = h.max;
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current = q.max;
                }
                let jars = {
                    let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                    na.buried_wines += 1;
                    na.buried_wines
                };
                format!("Simmered Yao-Beast Spiritual Hotpot & buried Aged Spirit-Wine (#{jars}; HP/Qi refilled & bottle stored)!")
            }
            NatalAlchemyAction::HostSectBanquet(poisoned) => {
                {
                    let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                    na.banquets_hosted += 1;
                }
                if poisoned {
                    if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                        c.karma = (c.karma - 20).clamp(-100, 100);
                    }
                    self.world_mut().resource_mut::<Reputation>().add("black_wind_bandits", -25);
                    self.world_mut().resource_mut::<WorldState>().push_chronicle(
                        day,
                        "Poisoned Banquet",
                        format!("{player_name} laced the sect feast with Gu-toxin (-20 Karma)!"),
                    );
                    "Hosted a Poisoned Banquet — rival attendees stagger beneath Gu venom (-20 Karma)!".to_string()
                } else {
                    self.world_mut().resource_mut::<Reputation>().add("azure_cloud_sect", 15);
                    self.world_mut().resource_mut::<Reputation>().add("emerald_market", 12);
                    "Hosted a grand Spirit-Wine Alliance Banquet (+15 Azure Cloud & +12 Emerald Guild rep)!".to_string()
                }
            }
            NatalAlchemyAction::PlayZitherAndCalligraphy(martial_melody) => {
                if martial_melody {
                    self.world_mut().resource_mut::<NatalAlchemyState>().sonic_zither_aura = 25;
                    "Struck the Frost-Jade Guqin in Seven-Kill Sonic Blade tempo (+3 sonic combat damage)!".to_string()
                } else {
                    if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                        c.heart_demon = c.heart_demon.saturating_sub(20);
                    }
                    if let Some(mut ps) = self.world_mut().get_mut::<PersonaStats>(player) {
                        ps.sanity = (ps.sanity + 15).min(100);
                    }
                    let harm = {
                        let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                        na.calligraphy_harmony_pct = (na.calligraphy_harmony_pct + 12).min(48);
                        na.calligraphy_harmony_pct
                    };
                    format!("Played Clear-Mind Zither & hung Feng Shui Dao Calligraphy (-20 Heart Demon, +15 Sanity, +{harm}% Harmony)!")
                }
            }
        };

        self.on_cauldron_action_for_tutorial(&act);
        if record {
            self.push_replay(crate::save::ReplayCommand::NatalAlchemy(act));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
