//! V3.9 Emergent Property-Driven Alchemy, Custom Quenching, Dantian Natal Treasures (*Benming Fabao*),
//! Embodied Artifact Spirits, Memory-Keeping Corpse Puppets, Hundred-Venom *Gu* Jars, Banquets & Zither/Calligraphy.

use crate::components::{
    Appearance, Body, Combat, Companion, Cultivation, DirectPlayerControl, DisplayName, Energy,
    Faction, Health, Intent, Inventory, ItemInstance, ItemKind, Qi, StableId, Vision, Viewshed,
};
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::persona_stats::{PersonaStats, adjust_sanity};
use crate::sim::Simulation;
use crate::social::Reputation;
use crate::surfaces::{SurfaceKind, place_surface};
use crate::systems::{GameTime, TICKS_PER_DAY, push_log};
use crate::world_history::ItemHistory;
use crate::world_sim::WorldState;
use bevy_ecs::prelude::{Component, Entity, Resource, World};
use serde::{Deserialize, Serialize};

/// Marks a physical allied orbiting Artifact Spirit construct spawned by `ProjectArtifactSpiritAvatar`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactSpiritAvatar {
    pub owner_sid: u64,
}

/// Discovered 3-slot Five-Element Cauldron recipe saved inside the Alchemy Recipe Notebook (`E2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredCauldronFormula {
    pub key: String,
    pub slot_kinds: [String; 3],
    pub fire: CauldronFire,
    pub result_item_id: String,
    pub result_name: String,
    pub harmony_score: i32,
    pub times_brewed: u32,
}

/// Classify a reagent `ItemKind` into one of the Five Elements (`Wood|Fire|Earth|Metal|Water`) and potency.
pub fn reagent_element_and_potency(item_kind: &str) -> (&'static str, i32) {
    let low = item_kind.to_ascii_lowercase();
    if low.contains("flame") || low.contains("fire") || low.contains("blood") || low.contains("ginseng") || low.contains("sun") {
        ("Fire", 28)
    } else if low.contains("frost") || low.contains("ice") || low.contains("water") || low.contains("lotus") || low.contains("wine") || low.contains("dew") {
        ("Water", 26)
    } else if low.contains("iron") || low.contains("metal") || low.contains("gold") || low.contains("sword") || low.contains("bronze") || low.contains("core") {
        ("Metal", 32)
    } else if low.contains("earth") || low.contains("stone") || low.contains("jade") || low.contains("ore") || low.contains("slag") || low.contains("essence") {
        ("Earth", 25)
    } else {
        ("Wood", 22)
    }
}

/// Compute Five-Phase generative harmony (`+`) vs. destructive clash (`-`) for 3 reagent elements.
pub fn cauldron_harmony_score(elems: [&str; 3], fire: CauldronFire) -> (i32, &'static str) {
    let generates = |a: &str, b: &str| {
        matches!((a, b), ("Wood", "Fire") | ("Fire", "Earth") | ("Earth", "Metal") | ("Metal", "Water") | ("Water", "Wood"))
    };
    let clashes = |a: &str, b: &str| {
        matches!((a, b), ("Wood", "Earth") | ("Earth", "Water") | ("Water", "Fire") | ("Fire", "Metal") | ("Metal", "Wood"))
    };
    let mut score = 50i32;
    for (a, b) in [(elems[0], elems[1]), (elems[1], elems[2]), (elems[0], elems[2])] {
        if generates(a, b) || generates(b, a) {
            score += 20;
        } else if clashes(a, b) || clashes(b, a) {
            score -= 22;
        } else if a == b {
            score += 6;
        }
    }
    match fire {
        CauldronFire::GentleSimmer => {
            if elems.contains(&"Water") || elems.contains(&"Wood") { score += 10; }
        }
        CauldronFire::SteadyFlame => score += 8,
        CauldronFire::FierceYangFire => {
            if elems.contains(&"Fire") || elems.contains(&"Metal") { score += 12; } else { score -= 12; }
        }
        CauldronFire::HeavenlyOverdrive => score -= 35,
    }
    let verdict = if score >= 85 {
        "Supreme Five-Phase Harmony"
    } else if score >= 55 {
        "Balanced Synthesis"
    } else if score >= 25 {
        "Volatile Mixture"
    } else {
        "Destructive Clash, Explosion Risk!"
    };
    (score, verdict)
}

fn despawn_artifact_avatars(world: &mut World) {
    let existing: Vec<Entity> = world
        .iter_entities()
        .filter(|er| er.contains::<ArtifactSpiritAvatar>())
        .map(|er| er.id())
        .collect();
    for e in existing {
        if let Ok(em) = world.get_entity_mut(e) {
            em.despawn();
        }
    }
}

pub(crate) fn spawn_artifact_avatar(world: &mut World, player: Entity, ppos: GridPos, fabao: &NatalFabao) {
    despawn_artifact_avatars(world);
    let Some(owner_sid) = world.get::<StableId>(player).map(|s| s.0) else { return };
    let map = world.resource::<TileMap>();
    let spot = Direction::ALL
        .into_iter()
        .map(|d| ppos.step(d))
        .find(|p| map.is_walkable(*p))
        .unwrap_or(ppos);
    let sid_val = {
        let mut ns = world.resource_mut::<crate::sim::NextStableId>();
        ns.0 += 1;
        ns.0
    };
    let hp_max = 35 + fabao.evolution_tier as i32 * 18;
    let dmg_min = 4 + fabao.evolution_tier as i32 * 2;
    let dmg_max = 8 + fabao.evolution_tier as i32 * 3;
    let faction = world.get::<Faction>(player).cloned().unwrap_or_else(|| Faction("player".to_string()));
    let mut e = world.spawn((
        StableId(sid_val),
        spot,
        DisplayName(format!("{} (Spirit)", fabao.spirit_name)),
        crate::components::CreatureKind("sword_spirit_sentinel".to_string()),
        ArtifactSpiritAvatar { owner_sid },
        Companion { leader: owner_sid },
        crate::companions::CompanionOrder {
            doctrine: crate::companions::CompanionDoctrine::SupportRanged,
            auto_pill_heal: false,
            ..Default::default()
        },
        Appearance { glyph: '✦', palette_index: 22, sprite: Some("sword_spirit_sentinel".to_string()) },
        Energy { current: 0, speed: 120 },
        Health { current: hp_max, max: hp_max },
        Combat { damage: crate::content::IntRange { min: dmg_min, max: dmg_max }, accuracy: 92, armor: 2 + fabao.evolution_tier as i32 },
        faction,
    ));
    e.insert((Vision { radius: 8 }, Viewshed::default(), Intent(None)));
}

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
    BindSpecificItem(u64),
    QuenchSpecificItem { item_sid: u64, medium: QuenchMedium },
    BrewThreeSlotCauldron { slots: [u64; 3], fire: CauldronFire },
    RebrewNotebookFormula(usize),
    /// Phase 7.5: Grounded material-fed Fabao, quench repair, physical puppets, buried wine, banquet & guqin.
    NurtureFabaoWithMaterial(u64),
    RepairCrackedRelic(u64),
    StudioRefineCorpsePuppet(u64),
    BuryWineJar(u64),
    UnearthWineJar(usize),
    StudioHostBanquet(bool),
    StudioPlayGuqin(bool),
    /// Phase 21: Sword Spirit & Lightning-Rod actions.
    BindSwordSpiritItem(u64),
    AppeaseSwordSpirit,
    PlantLightningRod,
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
    #[serde(default)]
    pub notebook: Vec<DiscoveredCauldronFormula>,
    #[serde(default)]
    pub three_slot_brews: u32,
    #[serde(default)]
    pub alchemical_foundation: u16,
    #[serde(default)]
    pub gu_roster: Vec<crate::gu_worms::GuWorm>,
    #[serde(default)]
    pub next_gu_id: u32,
    #[serde(default)]
    pub cellar_jars: Vec<BuriedWineJar>,
    #[serde(default)]
    pub zither_ready_tick: u64,
    #[serde(default)]
    pub gu_pit_wins: u32,
    #[serde(default)]
    pub gu_pit_losses: u32,
    #[serde(default)]
    pub gu_pit_last_log: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuriedWineJar {
    pub site_id: u16,
    pub pos: GridPos,
    pub buried_day: u32,
    pub reagent_name: String,
}

/// Extra pill-toxicity tolerance threshold granted by permanent Alchemical Foundation (`0..=30`).
pub fn alchemical_toxicity_threshold_bonus(world: &World, actor: bevy_ecs::prelude::Entity) -> u32 {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return 0;
    }
    world.get_resource::<NatalAlchemyState>().map_or(0, |na| na.alchemical_foundation as u32)
}

/// Extra realm breakthrough chance granted by permanent Alchemical Foundation (`0..=10%`).
pub fn alchemical_breakthrough_bonus(world: &World, actor: bevy_ecs::prelude::Entity) -> i32 {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return 0;
    }
    world.get_resource::<NatalAlchemyState>().map_or(0, |na| (na.alchemical_foundation as i32 / 3).min(10))
}

/// Dantian *Benming Fabao*, Embodied Artifact Avatar & Zither/Gu combat `(dmg_bonus, armor_bonus)`.
pub fn natal_fabao_combat_bonus(world: &World, actor: bevy_ecs::prelude::Entity) -> (i32, i32) {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return (0, 0);
    }
    let Some(na) = world.get_resource::<NatalAlchemyState>() else {
        return (0, 0);
    };
    let order = world
        .get::<Cultivation>(actor)
        .and_then(|c| world.resource::<crate::content::ContentRegistry>().realms.get(&c.realm))
        .map_or(0, |r| r.order);
    let r_mult = (1 + (order as i32 / 3) * (order as i32 / 2)).max(1);
    let mut dmg = 0i32;
    let mut arm = 0i32;
    if !na.natal.shattered && !na.natal.rogue_masterless && na.natal.evolution_tier > 0 {
        dmg += na.natal.evolution_tier as i32 * 3 * r_mult;
        arm += na.natal.evolution_tier as i32 * 2 * r_mult;
        if na.natal.phantom_avatar_active {
            dmg += 4 * r_mult;
        }
    }
    dmg += na.gu_rank as i32 * 2 * r_mult;
    let (gu_dmg, gu_arm, ..) = crate::gu_worms::active_gu_bonuses(world, actor);
    if !na.gu_roster.is_empty() {
        dmg = dmg - na.gu_rank as i32 * 2 * r_mult + gu_dmg;
        arm += gu_arm;
    }
    dmg += na.puppets.iter().map(|p| p.combat_power / 3).sum::<i32>().min(8) * r_mult;
    if na.sonic_zither_aura > 0 {
        dmg += 3 * r_mult;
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
                    crate::titles_epithets::award_player_epithet(self.world_mut(), "soot_faced_pill_bomber");
                    format!("BOOM! Overheated furnace exploded ({} blew the roof off, yielding Hallucinogenic Cauldron Slag & stinging soot!)", used_reagent)
                } else {
                    let potion_id = if used_reagent == "beast_core" || fire == CauldronFire::FierceYangFire {
                        "heaven_opening_pill"
                    } else {
                        "qi_gathering_pill"
                    };
                    let item = self.spawn_item(potion_id, ppos).map_err(|e| format!("{e}"))?;
                    let alchemy_flame = crate::dao_creation::active_custom_method(self.world(), player)
                        .is_some_and(|m| m.dao_law == crate::dao_creation::ScriptureLaw::AlchemyFlame);
                    self.world_mut().entity_mut(item).remove::<crate::grid::GridPos>();
                    if alchemy_flame
                        && let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(item)
                    {
                        inst.quality = "fine".to_string();
                    }
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(item);
                    }
                    let summary = format!(
                        "Emergent {potion_id} brewed from {used_reagent} at heat {}{}",
                        fire.heat(),
                        if alchemy_flame { " [Alchemy Flame]" } else { "" }
                    );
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
                let (was_rogue, now_active, fabao_snap) = {
                    let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                    if na.natal.evolution_tier == 0 || na.natal.shattered {
                        return Err("Nurture your Natal Treasure (Benming Fabao) inside your Dantian first!".to_string());
                    }
                    if na.natal.rogue_masterless {
                        na.natal.rogue_masterless = false;
                        na.natal.spirit_loyalty = 75;
                        (true, false, na.natal.clone())
                    } else {
                        na.natal.phantom_avatar_active = !na.natal.phantom_avatar_active;
                        (false, na.natal.phantom_avatar_active, na.natal.clone())
                    }
                };
                if was_rogue {
                    "Re-tamed your rogue Embodied Artifact Spirit back into your Natal Seal!".to_string()
                } else if now_active {
                    spawn_artifact_avatar(self.world_mut(), player, ppos, &fabao_snap);
                    format!("Embodied Spirit [{}] manifests a physical orbiting avatar beside you (+4 strike)!", fabao_snap.spirit_name)
                } else {
                    despawn_artifact_avatars(self.world_mut());
                    format!("[{}] returned quietly into your Lower Dantian.", fabao_snap.spirit_name)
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
                    format!("CRACK! [{bname}] shattered, severe Dantian Backlash wounds your vitality and Qi!")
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
                format!("Uncapped the Hundred-Venom Gu Refining Jar, Sovereign Gu King ascended to Rank {new_rank}/5!")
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
                    crate::titles_epithets::award_player_epithet(self.world_mut(), "three_corpse_poisoner");
                    "Hosted a Poisoned Banquet, rival attendees stagger beneath Gu venom (-20 Karma)!".to_string()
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
            NatalAlchemyAction::BindSpecificItem(item_sid) => {
                let target = self
                    .world()
                    .iter_entities()
                    .find(|er| er.get::<StableId>().is_some_and(|s| s.0 == item_sid))
                    .map(|er| er.id())
                    .ok_or("Item not found in pack or hands.")?;
                if self.world().get::<Qi>(player).is_none_or(|q| q.current < 4) {
                    return Err("Need 4 Qi and Essence Blood to bind a Natal Fabao inside your Lower Dantian.".to_string());
                }
                let iname = crate::items::display_name(self.world(), target);
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current -= 4;
                }
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    let blood = (h.current * 15 / 100).max(2);
                    h.current = (h.current - blood).max(1);
                }
                let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                na.natal.bound_name = iname.clone();
                na.natal.shattered = false;
                na.natal.rogue_masterless = false;
                na.natal.evolution_tier = na.natal.evolution_tier.clamp(1, 9);
                na.natal.dantian_nourishment += 15;
                na.natal.spirit_loyalty = na.natal.spirit_loyalty.max(60);
                if na.natal.spirit_name == "Dormant Sword-Spirit" {
                    na.natal.spirit_name = format!("{iname} Spirit");
                }
                format!("Bound {iname} inside your Lower Dantian with Essence Blood (Tier {}/9). Feed ores or beast cores to evolve it.", na.natal.evolution_tier)
            }
            NatalAlchemyAction::QuenchSpecificItem { item_sid, medium } => {
                let target = self
                    .world()
                    .iter_entities()
                    .find(|er| er.get::<StableId>().is_some_and(|s| s.0 == item_sid))
                    .map(|er| er.id())
                    .ok_or("Selected gear not found.")?;
                let (cur_ref, is_cracked) = self
                    .world()
                    .get::<ItemInstance>(target)
                    .map_or((0, false), |i| (i.refinement, i.cracked));
                if is_cracked {
                    return Err("Repair this cracked relic with ore before quenching it again.".to_string());
                }
                let iname = crate::items::display_name(self.world(), target);
                let near_water = self.world().resource::<crate::surfaces::SurfaceMap>().0.iter().any(|(gp, c)| {
                    gp.chebyshev(ppos) <= 2 && matches!(c.kind, SurfaceKind::SpiritSpring | SurfaceKind::Water)
                }) || self.world().iter_entities().any(|e| {
                    e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 3)
                        && e.get::<crate::components::PlacedStructure>().is_some_and(|ps| ps.kind == crate::components::BuildKind::SpiritWell)
                });
                let near_anvil = self.world().iter_entities().any(|e| {
                    e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 3)
                        && (e.get::<crate::components::PlacedStructure>().is_some_and(|ps| ps.kind == crate::components::BuildKind::ForgeAnvil)
                            || e.get::<crate::components::PlacedFurniture>().is_some_and(|pf| pf.def_id.contains("anvil") || pf.def_id.contains("forge")))
                });
                let find_unlk = |ids: &[&str]| {
                    self.world().get::<Inventory>(player).and_then(|inv| {
                        inv.items.iter().copied().find(|&e| {
                            !crate::storage_stacking::item_locked(self.world(), e)
                                && self.world().get::<ItemKind>(e).is_some_and(|k| ids.contains(&k.0.as_str()))
                        })
                    })
                };
                if cur_ref >= 9 {
                    return Err(format!("{iname} has already reached peak +9 refinement."));
                }
                match medium {
                    QuenchMedium::SpiritSpringQuench => {
                        if cur_ref >= 3 {
                            return Err("Spirit Spring quenching caps at +3. Use Yao Blood (+4 to +6) or Tribulation Lightning (+7 to +9).".to_string());
                        }
                        if self.world().get::<Qi>(player).is_none_or(|q| q.current < 2) {
                            return Err("Need 2 Qi for Spirit Spring quenching.".to_string());
                        }
                        if !near_water {
                            let cat = find_unlk(&["frost_lotus", "aged_spirit_wine"])
                                .ok_or("Stand near a Spirit Spring/Well or carry frost lotus or aged spirit wine.")?;
                            if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                                inv.items.retain(|&x| x != cat);
                            }
                            self.world_mut().despawn(cat);
                        }
                        if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                            q.current -= 2;
                        }
                    }
                    QuenchMedium::YaoBloodQuench => {
                        if cur_ref >= 6 {
                            return Err("Yao Blood quenching caps at +6. Use Tribulation Lightning for +7 to +9.".to_string());
                        }
                        if !near_anvil {
                            return Err("Stand within 3 tiles of a Forge Anvil for Yao Blood quenching.".to_string());
                        }
                        let cat = find_unlk(&["beast_core", "bloodline_essence"])
                            .ok_or("Need 1x beast core or bloodline essence to quench in Yao Blood.")?;
                        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                            inv.items.retain(|&x| x != cat);
                        }
                        self.world_mut().despawn(cat);
                    }
                    QuenchMedium::TribulationLightningQuench => {
                        let cat = find_unlk(&["heavenfall_star_iron"])
                            .ok_or("Need 1x heavenfall star iron to channel Tribulation Lightning quenching.")?;
                        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                            inv.items.retain(|&x| x != cat);
                        }
                        self.world_mut().despawn(cat);
                    }
                }
                let next_ref = cur_ref + 1;
                let forge_skill = crate::skills::skill_level(self.world(), player, crate::skills::SkillId::SpiritForging) as u64
                    + crate::skills::skill_level(self.world(), player, crate::skills::SkillId::FurnaceTamer) as u64 / 2;
                let success_pct: u64 = match (medium, next_ref) {
                    (QuenchMedium::SpiritSpringQuench, _) => 100,
                    (QuenchMedium::YaoBloodQuench, 1..=3) => 95,
                    (QuenchMedium::YaoBloodQuench, 4) => (75 + forge_skill).min(98),
                    (QuenchMedium::YaoBloodQuench, 5) => (60 + forge_skill).min(95),
                    (QuenchMedium::YaoBloodQuench, _) => (48 + forge_skill).min(92),
                    (QuenchMedium::TribulationLightningQuench, 1..=4) => 85,
                    (QuenchMedium::TribulationLightningQuench, 5..=6) => (62 + forge_skill).min(95),
                    (QuenchMedium::TribulationLightningQuench, 7) => (48 + forge_skill).min(90),
                    (QuenchMedium::TribulationLightningQuench, 8) => (38 + forge_skill).min(85),
                    (QuenchMedium::TribulationLightningQuench, _) => (28 + forge_skill).min(80),
                };
                let roll = crate::rng::splitmix64(self.seed() ^ item_sid ^ (day as u64).wrapping_mul(31) ^ (next_ref as u64)) % 100;
                if roll >= success_pct {
                    let downgraded = cur_ref.saturating_sub(1);
                    if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(target) {
                        inst.refinement = downgraded;
                        inst.cracked = true;
                    }
                    if medium == QuenchMedium::TribulationLightningQuench
                        && let Some(mut h) = self.world_mut().get_mut::<Health>(player)
                    {
                        h.current = (h.current - 6).max(1);
                    }
                    {
                        let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                        if na.natal.bound_name == iname {
                            na.natal.spirit_loyalty = (na.natal.spirit_loyalty - 12).max(0);
                        }
                    }
                    format!("Quench failed ({success_pct}% chance)! {iname} cracked and downgraded to +{downgraded}. Repair it with ore before quenching again.")
                } else {
                    let year = self.world_state().history.current_year;
                    let era = self.world_state().history.active_era_name().to_string();
                    if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(target) {
                        inst.refinement = next_ref.min(9);
                        let h = inst.history.get_or_insert_with(|| ItemHistory {
                            artifact_title: Some(format!("{player_name}'s Quenched {iname}")),
                            creator: player_name.clone(),
                            forged_year: year,
                            era_name: era,
                            past_owners: vec![player_name.clone()],
                            notable_kills: Vec::new(),
                            provenance_events: Vec::new(),
                        });
                        h.provenance_events.push(format!("Quenched in {} (Day {day})", medium.label()));
                    }
                    crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::SpiritForging, 6);
                    format!("Quenched {iname} in {} (+{next_ref} refinement).", medium.label())
                }
            }
            NatalAlchemyAction::BrewThreeSlotCauldron { slots, fire } => {
                // Phase 7.5: Never conjure phantom Wild Spirit Moss. Require 2 to 3 real carried items.
                let mut kinds: [String; 3] = [String::new(), String::new(), String::new()];
                let mut used_ents = Vec::new();
                for (idx, sid) in slots.iter().enumerate() {
                    if *sid == 0 {
                        continue;
                    }
                    let Some(ie) = self
                        .world()
                        .get::<Inventory>(player)
                        .and_then(|inv| inv.items.iter().copied().find(|&e| {
                            !crate::storage_stacking::item_locked(self.world(), e)
                                && self.world().get::<StableId>(e).is_some_and(|s| s.0 == *sid)
                        }))
                    else {
                        return Err("One of the chosen cauldron reagents is missing or locked.".to_string());
                    };
                    if used_ents.contains(&ie) {
                        return Err("Pick distinct reagent units for each cauldron slot.".to_string());
                    }
                    kinds[idx] = self.world().get::<ItemKind>(ie).map_or_else(String::new, |k| k.0.clone());
                    used_ents.push(ie);
                }
                if used_ents.len() < 2 {
                    return Err("Slot at least 2 real carried reagents into the cauldron before igniting.".to_string());
                }
                if self.world().get::<Qi>(player).is_none_or(|q| q.current < 3) {
                    return Err("Need 3 Qi to control the cauldron flame.".to_string());
                }
                let near_cauldron = self.world().iter_entities().any(|e| {
                    e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 3)
                        && (e.get::<crate::components::PlacedStructure>().is_some_and(|ps| ps.kind == crate::components::BuildKind::PillFurnace)
                            || e.get::<crate::components::PlacedFurniture>().is_some_and(|pf| {
                                pf.def_id.contains("cauldron") || pf.def_id.contains("furnace") || pf.def_id.contains("hearth")
                            }))
                }) || self.natal_alchemy().natal.bound_name.to_ascii_lowercase().contains("cauldron");
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current -= 3;
                }
                for ie in used_ents {
                    if let Some(mut inv_mut) = self.world_mut().get_mut::<Inventory>(player) {
                        inv_mut.items.retain(|x| *x != ie);
                    }
                    if self.world().get_entity(ie).is_ok() {
                        self.world_mut().despawn(ie);
                    }
                }
                let active_elems: Vec<(&str, i32)> = kinds
                    .iter()
                    .filter(|k| !k.is_empty())
                    .map(|k| reagent_element_and_potency(k))
                    .collect();
                let e0 = active_elems.first().copied().unwrap_or(("Wood", 20));
                let e1 = active_elems.get(1).copied().unwrap_or(e0);
                let e2 = active_elems.get(2).copied().unwrap_or(e0);
                let (mut harmony, _) = cauldron_harmony_score([e0.0, e1.0, e2.0], fire);
                harmony += crate::main_saga::signature_companion_cauldron_harmony_bonus(self.world());
                if crate::ecology_phenomena::active_hexagram(self.world()) == Some(4) {
                    harmony += 15;
                }
                if near_cauldron {
                    harmony += 8;
                } else {
                    harmony -= 10;
                }
                if crate::dao_creation::active_custom_method(self.world(), player)
                    .is_some_and(|m| m.dao_law == crate::dao_creation::ScriptureLaw::AlchemyFlame)
                {
                    harmony = (harmony + 10).min(100);
                }
                let verdict = if harmony >= 85 {
                    "Supreme Five Phase Harmony"
                } else if harmony >= 55 {
                    "Balanced Synthesis"
                } else if harmony >= 25 {
                    "Volatile Mixture"
                } else {
                    "Destructive Clash: Explosion Risk"
                };
                if harmony < 25 || fire == CauldronFire::HeavenlyOverdrive {
                    place_surface(self.world_mut(), ppos.step(Direction::E), SurfaceKind::Fire, Some(4));
                    if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                        h.current = (h.current - 4).max(1);
                    }
                    adjust_sanity(self.world_mut(), player, -14, "destructive cauldron clash");
                    let slag = self.spawn_item("hallucinogenic_pill_slag", ppos).map_err(|e| format!("{e}"))?;
                    self.world_mut().entity_mut(slag).remove::<GridPos>();
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(slag);
                    }
                    {
                        let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                        na.cauldron_explosions += 1;
                        na.last_cauldron_brew = Some(format!("BOOM! {verdict} (Harmony {harmony}) -> Slag"));
                    }
                    crate::titles_epithets::award_player_epithet(self.world_mut(), "soot_faced_pill_bomber");
                    format!("CAULDRON CLASH ({verdict}, Harmony {harmony})! Black soot coats your face, leaving Hallucinogenic Pill Slag.")
                } else {
                    let has_venom = kinds.iter().any(|k| k.contains("venom") || k.contains("larva") || k.contains("slag"));
                    let has_blood = kinds.iter().any(|k| k.contains("blood") || k.contains("corpse") || k.contains("moss"));
                    let total_potency: i32 = active_elems.iter().map(|x| x.1).sum();
                    let result_id = if has_venom && has_blood && fire == CauldronFire::FierceYangFire && self.content().items.contains_key("three_corpse_brain_pill") {
                        "three_corpse_brain_pill"
                    } else if harmony >= 85 && total_potency >= 75 && self.content().items.contains_key("jade_lotus_rebirth_pill") {
                        "jade_lotus_rebirth_pill"
                    } else if harmony >= 75 && self.content().items.contains_key("heaven_opening_pill") {
                        "heaven_opening_pill"
                    } else if active_elems.iter().any(|x| x.0 == "Water") {
                        if self.content().items.contains_key("meridian_mending_pill") { "meridian_mending_pill" } else { "qi_gathering_pill" }
                    } else {
                        "qi_gathering_pill"
                    };
                    let item = self.spawn_item(result_id, ppos).map_err(|e| format!("{e}"))?;
                    let res_name = crate::items::display_name(self.world(), item);
                    self.world_mut().entity_mut(item).remove::<GridPos>();
                    if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(item) {
                        inst.quality = if harmony >= 85 {
                            "supreme".to_string()
                        } else if harmony >= 65 {
                            "fine".to_string()
                        } else if harmony >= 45 {
                            "standard".to_string()
                        } else {
                            "crude".to_string()
                        };
                    }
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.push(item);
                    }
                    let mut sorted_kinds = kinds.clone();
                    sorted_kinds.sort();
                    let key = format!("{}|{}|{}|{fire:?}", sorted_kinds[0], sorted_kinds[1], sorted_kinds[2]);
                    let found_gain: u16 = if harmony >= 85 { 3 } else if harmony >= 55 { 1 } else { 0 };
                    let brews = {
                        let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                        na.three_slot_brews += 1;
                        if found_gain > 0 {
                            na.alchemical_foundation = (na.alchemical_foundation + found_gain).min(30);
                        }
                        na.last_cauldron_brew = Some(format!("{res_name} (Harmony {harmony} · {verdict})"));
                        if let Some(existing) = na.notebook.iter_mut().find(|f| f.key == key) {
                            existing.times_brewed += 1;
                            existing.harmony_score = existing.harmony_score.max(harmony);
                        } else {
                            na.notebook.push(DiscoveredCauldronFormula {
                                key,
                                slot_kinds: kinds.clone(),
                                fire,
                                result_item_id: result_id.to_string(),
                                result_name: res_name.clone(),
                                harmony_score: harmony,
                                times_brewed: 1,
                            });
                        }
                        na.three_slot_brews
                    };
                    let found_note = if found_gain > 0 {
                        format!(" (+{found_gain} Alchemical Foundation)")
                    } else {
                        String::new()
                    };
                    let mut spirit_note = String::new();
                    if harmony >= 90 && total_potency >= 78 && brews.is_multiple_of(3) && !self.in_overworld_map()
                        && let Some(sn) = crate::mishaps::maybe_spawn_sentient_pill_on_alchemy(self.world_mut(), player, "")
                    {
                        spirit_note = format!(" {sn}");
                    }
                    crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::FurnaceTamer, if harmony >= 85 { 14 } else { 8 });
                    if harmony >= 85 || brews >= 2 {
                        crate::titles_epithets::award_player_epithet(self.world_mut(), "nine_kiln_ash_palm");
                    }
                    format!("3 Slot Cauldron ({verdict}, Harmony {harmony}): distilled {res_name} & saved formula to Notebook!{found_note}{spirit_note}")
                }
            }
            NatalAlchemyAction::RebrewNotebookFormula(idx) => {
                let formula = self
                    .natal_alchemy()
                    .notebook
                    .get(idx)
                    .cloned()
                    .ok_or("No saved recipe at that Notebook slot.")?;
                let mut chosen: [u64; 3] = [0, 0, 0];
                let mut picked_ents = Vec::new();
                let inv_items = self.world().get::<Inventory>(player).map(|i| i.items.clone()).unwrap_or_default();
                for (si, want_kind) in formula.slot_kinds.iter().enumerate() {
                    if want_kind.is_empty() {
                        chosen[si] = 0;
                        continue;
                    }
                    let Some(found) = inv_items.iter().copied().find(|&ie| {
                        !picked_ents.contains(&ie)
                            && !crate::storage_stacking::item_locked(self.world(), ie)
                            && self.world().get::<ItemKind>(ie).is_some_and(|k| k.0 == *want_kind)
                    }) else {
                        return Err(format!("Missing reagent {} to re-brew {}.", want_kind.replace('_', " "), formula.result_name));
                    };
                    picked_ents.push(found);
                    chosen[si] = self.world().get::<StableId>(found).map_or(0, |s| s.0);
                }
                return self.natal_alchemy_action_inner(
                    NatalAlchemyAction::BrewThreeSlotCauldron { slots: chosen, fire: formula.fire },
                    record,
                );
            }
            NatalAlchemyAction::NurtureFabaoWithMaterial(mat_sid) => {
                if self.natal_alchemy().natal.evolution_tier == 0 {
                    return Err("Bind a real weapon or relic inside your Dantian first.".to_string());
                }
                if self.world().get::<Qi>(player).is_none_or(|q| q.current < 4) {
                    return Err("Need 4 Qi to feed your Natal Fabao.".to_string());
                }
                let mat_e = self
                    .world()
                    .get::<Inventory>(player)
                    .and_then(|inv| {
                        inv.items.iter().copied().find(|&e| {
                            !crate::storage_stacking::item_locked(self.world(), e)
                                && self.world().get::<StableId>(e).is_some_and(|s| s.0 == mat_sid)
                        })
                    })
                    .ok_or("Selected nourishment material is missing or locked.")?;
                let kind = self.world().get::<ItemKind>(mat_e).map(|k| k.0.clone()).unwrap_or_default();
                let gain = if kind.contains("star_iron") || kind.contains("mid_spirit") {
                    45
                } else if kind.contains("beast_core") || kind.contains("jade") {
                    32
                } else {
                    22
                };
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.retain(|&x| x != mat_e);
                }
                self.world_mut().despawn(mat_e);
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current -= 4;
                }
                let cap_tier = (realm_order as u8 + 2).clamp(1, 9);
                let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                na.natal.shattered = false;
                na.natal.dantian_nourishment += gain;
                na.natal.spirit_loyalty = (na.natal.spirit_loyalty + 8).min(100);
                let needed_tier = (1 + (na.natal.dantian_nourishment / 60).max(0) as u8).min(cap_tier);
                if needed_tier > na.natal.evolution_tier {
                    na.natal.evolution_tier = needed_tier;
                }
                format!(
                    "Fed 1x {} to {} (+{gain} nourishment -> {}, Tier {}/9, Loyalty {}%).",
                    kind.replace('_', " "),
                    na.natal.bound_name,
                    na.natal.dantian_nourishment,
                    na.natal.evolution_tier,
                    na.natal.spirit_loyalty
                )
            }
            NatalAlchemyAction::RepairCrackedRelic(item_sid) => {
                let target = self
                    .world()
                    .iter_entities()
                    .find(|er| er.get::<StableId>().is_some_and(|s| s.0 == item_sid))
                    .map(|er| er.id())
                    .ok_or("Relic not found.")?;
                if !self.world().get::<ItemInstance>(target).is_some_and(|i| i.cracked) {
                    return Err("That relic is not cracked.".to_string());
                }
                let ore = self
                    .world()
                    .get::<Inventory>(player)
                    .and_then(|inv| {
                        inv.items.iter().copied().find(|&e| {
                            !crate::storage_stacking::item_locked(self.world(), e)
                                && self.world().get::<ItemKind>(e).is_some_and(|k| matches!(k.0.as_str(), "spirit_iron_ore" | "cut_stone_block" | "polished_jade_slab"))
                        })
                    })
                    .ok_or("Need 1x spirit iron ore, cut stone block, or jade slab to mend a cracked relic.")?;
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.retain(|&x| x != ore);
                }
                self.world_mut().despawn(ore);
                if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(target) {
                    inst.cracked = false;
                }
                let iname = crate::items::display_name(self.world(), target);
                format!("Mended the fractures along {iname}. Full stats restored.")
            }
            NatalAlchemyAction::StudioRefineCorpsePuppet(corpse_sid) => {
                let soul_tier = self.world().resource::<crate::ascension_paths::AscensionPathsState>().soul.soul_tier;
                let max_puppets = 1 + (soul_tier as usize / 2);
                if self.natal_alchemy().puppets.len() >= max_puppets {
                    return Err(format!("Soul thread limit reached ({max_puppets} puppet(s)). Advance your Soul Path to command more."));
                }
                let corpse_e = self
                    .world()
                    .iter_entities()
                    .find(|e| {
                        e.get::<crate::components::Dead>().is_some()
                            && e.get::<crate::components::Corpse>().is_some()
                            && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 1)
                            && (corpse_sid == 0 || e.get::<StableId>().is_some_and(|s| s.0 == corpse_sid))
                    })
                    .map(|e| e.id());
                if let Some(ce) = corpse_e {
                    let msg = self.refine_corpse_puppet(ce)?;
                    self.world_mut().resource_mut::<NatalAlchemyState>().puppets.push(MemoryPuppetRecord {
                        original_name: "Refined Corpse Puppet".to_string(),
                        retained_technique: "Remnant Echo Strike".to_string(),
                        haunting_memory: format!("Raised on Day {day}"),
                        combat_power: 14,
                    });
                    msg
                } else {
                    return Err("Stand beside a preserved corpse and carry a corpse refining puppet talisman to raise a Corpse Puppet.".to_string());
                }
            }
            NatalAlchemyAction::BuryWineJar(reagent_sid) => {
                let mat_e = self
                    .world()
                    .get::<Inventory>(player)
                    .and_then(|inv| {
                        inv.items.iter().copied().find(|&e| {
                            !crate::storage_stacking::item_locked(self.world(), e)
                                && self.world().get::<StableId>(e).is_some_and(|s| s.0 == reagent_sid)
                        })
                    })
                    .ok_or("Pick a carried herb or reagent to ferment inside the buried jar.")?;
                let paid = self
                    .world_mut()
                    .get_mut::<crate::components::Wallet>(player)
                    .is_some_and(|mut w| w.pay_copper_value(5));
                if !paid {
                    return Err("Need 5c for a sealed earthenware wine jar.".to_string());
                }
                let rname = crate::items::display_name(self.world(), mat_e);
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.retain(|&x| x != mat_e);
                }
                self.world_mut().despawn(mat_e);
                let site_id = self.world_state().current_site;
                let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                na.cellar_jars.push(BuriedWineJar {
                    site_id,
                    pos: ppos,
                    buried_day: day,
                    reagent_name: rname.clone(),
                });
                na.buried_wines = na.cellar_jars.len() as u16;
                format!("Sealed {rname} spirit wine beneath the soil (Day {day}). Age 30+ days for Fine or 180+ days for Century Nectar.")
            }
            NatalAlchemyAction::UnearthWineJar(idx) => {
                let current_site = self.world_state().current_site;
                let jar = {
                    let mut na = self.world_mut().resource_mut::<NatalAlchemyState>();
                    let Some(peek) = na.cellar_jars.get(idx) else {
                        return Err("No buried wine jar at that slot.".to_string());
                    };
                    if peek.site_id != current_site || peek.pos.chebyshev(ppos) > 1 {
                        return Err("Walk back to the tile where you buried this wine jar to unearth it.".to_string());
                    }
                    let j = na.cellar_jars.remove(idx);
                    na.buried_wines = na.cellar_jars.len() as u16;
                    j
                };
                let aged = day.saturating_sub(jar.buried_day);
                let quality = if aged >= 180 { "supreme" } else if aged >= 30 { "fine" } else { "standard" };
                let wine = self.spawn_item("aged_spirit_wine", ppos).map_err(|e| format!("{e}"))?;
                self.world_mut().entity_mut(wine).remove::<GridPos>();
                if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(wine) {
                    inst.quality = quality.to_string();
                }
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                    inv.items.push(wine);
                }
                if aged >= 180
                    && let Some(mut q) = self.world_mut().get_mut::<Qi>(player)
                {
                    q.max += 2;
                    q.current = q.max;
                }
                format!("Unearthed {quality} {} spirit wine aged {aged} day(s).", jar.reagent_name)
            }
            NatalAlchemyAction::StudioHostBanquet(poisoned) => {
                let wines: Vec<Entity> = self
                    .world()
                    .get::<Inventory>(player)
                    .map(|inv| {
                        inv.items
                            .iter()
                            .copied()
                            .filter(|&e| {
                                !crate::storage_stacking::item_locked(self.world(), e)
                                    && self.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "aged_spirit_wine")
                            })
                            .take(2)
                            .collect()
                    })
                    .unwrap_or_default();
                if wines.len() < 2 {
                    return Err("Hosting a banquet requires 2 jars of aged spirit wine in your pack.".to_string());
                }
                if poisoned {
                    let pill = self.world().get::<Inventory>(player).and_then(|inv| {
                        inv.items.iter().copied().find(|&e| {
                            !crate::storage_stacking::item_locked(self.world(), e)
                                && self.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "three_corpse_brain_pill")
                        })
                    });
                    let has_venom_gu = self.natal_alchemy().gu_roster.iter().any(|g| g.in_aperture && !g.dormant && g.rank >= 2);
                    if pill.is_none() && !has_venom_gu {
                        return Err("A poisoned banquet needs 1x three corpse brain pill or a hosted Rank 2+ Gu worm.".to_string());
                    }
                    if let Some(pe) = pill {
                        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                            inv.items.retain(|&x| x != pe);
                        }
                        self.world_mut().despawn(pe);
                    }
                }
                for we in wines {
                    if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
                        inv.items.retain(|&x| x != we);
                    }
                    self.world_mut().despawn(we);
                }
                self.world_mut().resource_mut::<NatalAlchemyState>().banquets_hosted += 1;
                let guests: Vec<(Entity, String)> = self
                    .world()
                    .iter_entities()
                    .filter(|e| {
                        e.id() != player
                            && e.get::<crate::components::Dead>().is_none()
                            && e.get::<Health>().is_some()
                            && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 5)
                    })
                    .take(3)
                    .map(|e| (e.id(), e.get::<DisplayName>().map_or_else(|| "Guest".to_string(), |d| d.0.clone())))
                    .collect();
                if poisoned {
                    if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                        c.karma = (c.karma - 20).clamp(-100, 100);
                    }
                    for (ge, gname) in &guests {
                        if let Some(mut h) = self.world_mut().get_mut::<Health>(*ge) {
                            h.current = (h.max * 35 / 100).max(1);
                        }
                        let gsid = self.world().get::<StableId>(*ge).map_or(0, |s| s.0);
                        self.world_mut().resource_mut::<crate::martial_medicine::MartialMedicineState>().leashed_servants.push(
                            crate::martial_medicine::ThreeCorpseLeash {
                                victim_name: gname.clone(),
                                victim_sid: gsid,
                                days_remaining: 30,
                                obedient: true,
                            },
                        );
                    }
                    crate::titles_epithets::award_player_epithet(self.world_mut(), "three_corpse_poisoner");
                    format!("Hosted a poisoned banquet: {} nearby guest(s) collapsed under venom (-20 Karma).", guests.len())
                } else {
                    for (ge, _) in &guests {
                        if crate::social::has_memory(self.world(), *ge) {
                            crate::social::remember(self.world_mut(), *ge, player, "shared aged spirit wine at a feast", 18, true);
                        }
                    }
                    self.world_mut().resource_mut::<Reputation>().add("azure_cloud_sect", 10);
                    format!("Hosted a warm Spirit Wine banquet for {} nearby guest(s) (+18 opinion, +10 Rep).", guests.len())
                }
            }
            NatalAlchemyAction::StudioPlayGuqin(martial_melody) => {
                let has_zither = self.world().get::<Inventory>(player).is_some_and(|inv| {
                    inv.items.iter().any(|&e| self.world().get::<ItemKind>(e).is_some_and(|k| k.0 == "jade_guqin_zither"))
                }) || self.world().iter_entities().any(|e| {
                    e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 2)
                        && e.get::<crate::components::PlacedFurniture>().is_some_and(|pf| pf.def_id.contains("zither"))
                });
                if !has_zither {
                    return Err("Carry a Seven String Jade Guqin or sit beside a zither table to play.".to_string());
                }
                let now_tick = self.world().resource::<GameTime>().ticks;
                let ready = self.natal_alchemy().zither_ready_tick;
                if now_tick < ready {
                    return Err(format!("Guqin strings still vibrate ({} ticks cooldown).", ready - now_tick));
                }
                if self.world().get::<Qi>(player).is_none_or(|q| q.current < 4) {
                    return Err("Need 4 Qi to channel a Guqin melody.".to_string());
                }
                if let Some(mut q) = self.world_mut().get_mut::<Qi>(player) {
                    q.current -= 4;
                }
                self.world_mut().resource_mut::<NatalAlchemyState>().zither_ready_tick = now_tick + 25;
                crate::skills::practice(self.world_mut(), player, crate::skills::SkillId::GuqinMusic, 8);
                let g_lv = crate::skills::skill_level(self.world(), player, crate::skills::SkillId::GuqinMusic) as i32;
                if martial_melody {
                    self.world_mut().resource_mut::<NatalAlchemyState>().sonic_zither_aura = 25;
                    let dmg = 6 + g_lv / 3;
                    let foes: Vec<Entity> = self
                        .world()
                        .iter_entities()
                        .filter(|e| {
                            e.id() != player
                                && e.contains::<crate::components::HostileAi>()
                                && e.get::<crate::components::Dead>().is_none()
                                && e.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 4)
                        })
                        .map(|e| e.id())
                        .collect();
                    let hits = foes.len();
                    for fe in foes {
                        crate::systems::deal_systemic_damage(self.world_mut(), fe, Some(player), dmg);
                    }
                    format!("Unleashed Seven Kill Sonic Ring ({dmg} dmg across {hits} nearby foe(s), +25t aura).")
                } else {
                    if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                        c.heart_demon = c.heart_demon.saturating_sub((14 + g_lv / 5).max(1) as u32);
                    }
                    if let Some(mut ps) = self.world_mut().get_mut::<PersonaStats>(player) {
                        ps.sanity = (ps.sanity + 12).min(100);
                    }
                    "Played Clear Mind Guqin melody: calmed heart demon pressure and steadied sanity.".to_string()
                }
            }
            NatalAlchemyAction::BindSwordSpiritItem(item_sid) => {
                let target_e = if item_sid == 0 {
                    self.world()
                        .get::<Body>(player)
                        .and_then(|b| b.parts.iter().find(|p| p.kind == "hand").and_then(|p| p.equipped))
                        .or_else(|| self.world().get::<Inventory>(player).and_then(|i| i.items.first().copied()))
                        .ok_or("Equip or carry a weapon to bind a Sword Spirit.")?
                } else {
                    self.world()
                        .iter_entities()
                        .find(|e| e.get::<StableId>().is_some_and(|s| s.0 == item_sid))
                        .map(|e| e.id())
                        .ok_or("Selected item is no longer present.")?
                };
                let wsid = self.world().get::<StableId>(target_e).map_or(0, |s| s.0);
                let wname = crate::items::display_name(self.world(), target_e);
                {
                    let mut cs = self.world_mut().resource_mut::<crate::chaos::ChaosState>();
                    cs.sword_spirit.bound_weapon_sid = Some(wsid);
                    cs.sword_spirit.jealousy = 0;
                    cs.sword_spirit.rebellious = false;
                }
                format!("Blood-bound your Sword Spirit to [{wname}]. Swapping to another weapon will stir its jealousy!")
            }
            NatalAlchemyAction::AppeaseSwordSpirit => {
                crate::chaos::appease_sword_spirit(self.world_mut(), player)?
            }
            NatalAlchemyAction::PlantLightningRod => {
                crate::chaos::deploy_lightning_rod(self.world_mut(), player, ppos)?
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
