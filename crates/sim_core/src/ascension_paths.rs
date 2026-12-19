//! V3.6 Rootless Body-Tempering Ascension (*Ti Xiu*), Pure Soul Sovereign & Playable Heart Demon (*Xinmo*).

use crate::components::*;
use crate::dungeon::{Dungeon, floor_layout, rows_to_tileset, tileset_rows};
use crate::fov::TileSet;
use crate::grid::{GridPos, Tile, TileMap};
use crate::save::{EntitySave, ReplayCommand, save_entity, spawn_entities};
use crate::sim::{ActiveBiome, Simulation, ZoneName};
use crate::species::{NonHumanState, PlayableSpecies, species_of};
use crate::surfaces::SurfaceMap;
use crate::systems::{GameTime, PlayerVision, TICKS_PER_DAY, push_log};
use crate::world_sim::{SiteSnapshot, WorldState};
use bevy_ecs::prelude::{Entity, Resource, With, Without, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Full 9-Realm Body-Tempering Ascension Path (*Ti Xiu*), executable with `0` Spirit Root or shattered Dantian.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyTemperingRealm {
    #[default]
    Untempered,
    SinewAndSkin,
    BronzeBones,
    IronViscera,
    VisceralBloodFurnace,
    GoldenJadeMarrow,
    DiamondVajraSovereign,
    DragonElephantSaint,
    UndyingMartialSaint,
    ShatterVoidBodyGod,
}

impl BodyTemperingRealm {
    pub const fn tier(self) -> u8 {
        match self {
            Self::Untempered => 0,
            Self::SinewAndSkin => 1,
            Self::BronzeBones => 2,
            Self::IronViscera => 3,
            Self::VisceralBloodFurnace => 4,
            Self::GoldenJadeMarrow => 5,
            Self::DiamondVajraSovereign => 6,
            Self::DragonElephantSaint => 7,
            Self::UndyingMartialSaint => 8,
            Self::ShatterVoidBodyGod => 9,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Untempered => "Mortal Frame (Untempered)",
            Self::SinewAndSkin => "1. Sinew & Skin",
            Self::BronzeBones => "2. Bronze Bones",
            Self::IronViscera => "3. Iron-Clad Viscera",
            Self::VisceralBloodFurnace => "4. Visceral Blood-Furnace",
            Self::GoldenJadeMarrow => "5. Golden Jade Marrow",
            Self::DiamondVajraSovereign => "6. Diamond Vajra Sovereign",
            Self::DragonElephantSaint => "7. Dragon-Elephant Body Saint",
            Self::UndyingMartialSaint => "8. Undying Martial Saint",
            Self::ShatterVoidBodyGod => "9. Shatter-Void Body God (Ascended)",
        }
    }

    pub const fn next(self) -> Option<Self> {
        match self {
            Self::Untempered => Some(Self::SinewAndSkin),
            Self::SinewAndSkin => Some(Self::BronzeBones),
            Self::BronzeBones => Some(Self::IronViscera),
            Self::IronViscera => Some(Self::VisceralBloodFurnace),
            Self::VisceralBloodFurnace => Some(Self::GoldenJadeMarrow),
            Self::GoldenJadeMarrow => Some(Self::DiamondVajraSovereign),
            Self::DiamondVajraSovereign => Some(Self::DragonElephantSaint),
            Self::DragonElephantSaint => Some(Self::UndyingMartialSaint),
            Self::UndyingMartialSaint => Some(Self::ShatterVoidBodyGod),
            Self::ShatterVoidBodyGod => None,
        }
    }

    pub const fn required_crucible(self) -> i32 {
        match self {
            Self::Untempered => 60,
            Self::SinewAndSkin => 135,
            Self::BronzeBones => 260,
            Self::IronViscera => 480,
            Self::VisceralBloodFurnace => 820,
            Self::GoldenJadeMarrow => 1350,
            Self::DiamondVajraSovereign => 2150,
            Self::DragonElephantSaint => 3300,
            Self::UndyingMartialSaint => 5000,
            Self::ShatterVoidBodyGod => 0,
        }
    }
}

/// Natural crucible hazard choices for flesh-forging (*Ti Xiu*).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrucibleHazard {
    LavaCrucible,
    GlacierAbyss,
    TitanGravity,
}

impl CrucibleHazard {
    pub const fn label(self) -> &'static str {
        match self {
            Self::LavaCrucible => "Earth-Fire Lava Crucible",
            Self::GlacierAbyss => "Extreme-Yin Glacier Abyss",
            Self::TitanGravity => "Nine-Earth Titan Gravity Chamber",
        }
    }
}

/// Interactive V3.6 actions across *Ti Xiu* Body-Tempering, Pure Soul Sovereign, and *Xinmo* Mind-Sea.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AscensionPathAction {
    FeastBeastMeat,
    BoilingYaoBloodBath,
    ToggleWeightedShackles,
    TemperInHazard(CrucibleHazard),
    BreakthroughBodyRealm,
    PunchAscensionThunder,
    RefineSoulSense,
    BreakthroughSoulTier,
    AstralNightProjection,
    CastIllusionDomain,
    FormTelekineticBladeArray,
    WhisperHostFlaw,
    EnterMindSea,
    ConquerOrExitMindSea,
    MaintainMasquerade,
    PlantDemonSeed,
    BodyHopDemonSeed,
    ContinueAsHeartDemon,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TiXiuTrack {
    pub realm: BodyTemperingRealm,
    pub blood_vitality: i32,
    pub max_blood_vitality: i32,
    pub crucible_progress: i32,
    pub shackles_worn: bool,
    pub unlatched_burst_turns: u16,
    #[serde(default)]
    pub last_temper_tick: u64,
}

impl Default for TiXiuTrack {
    fn default() -> Self {
        Self {
            realm: BodyTemperingRealm::Untempered,
            blood_vitality: 25,
            max_blood_vitality: 35,
            crucible_progress: 0,
            shackles_worn: false,
            unlatched_burst_turns: 0,
            last_temper_tick: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoulSovereignTrack {
    pub soul_tier: u8,
    pub soul_force: i32,
    pub max_soul_force: i32,
    pub astral_projection_turns: u16,
    pub illusion_domain_turns: u16,
    pub telekinetic_blades: u8,
    #[serde(default)]
    pub soul_exp: i32,
    #[serde(default)]
    pub last_refine_tick: u64,
}

impl Default for SoulSovereignTrack {
    fn default() -> Self {
        Self {
            soul_tier: 0,
            soul_force: 20,
            max_soul_force: 30,
            astral_projection_turns: 0,
            illusion_domain_turns: 0,
            telekinetic_blades: 0,
            soul_exp: 0,
            last_refine_tick: 0,
        }
    }
}

pub const fn soul_tier_required_exp(tier: u8) -> i32 {
    match tier {
        0 => 70,
        1 => 160,
        2 => 320,
        3 => 600,
        4 => 1050,
        5 => 1750,
        _ => 0,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct XinmoTrack {
    pub host_name: String,
    pub host_realm: String,
    pub host_obsession: u8,
    pub erosion: i32,
    pub seized_body: bool,
    pub masquerade: i32,
    pub demon_seeds: u8,
    pub in_mind_sea: bool,
    pub return_pos: Option<GridPos>,
    pub saved_outer_snapshot: Option<Box<SiteSnapshot>>,
}

impl Default for XinmoTrack {
    fn default() -> Self {
        Self {
            host_name: "Senior Disciple Lin Xuan".to_string(),
            host_realm: "foundation_establishment".to_string(),
            host_obsession: 64,
            erosion: 25,
            seized_body: false,
            masquerade: 85,
            demon_seeds: 0,
            in_mind_sea: false,
            return_pos: None,
            saved_outer_snapshot: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Resource, Serialize, Deserialize)]
#[serde(default)]
pub struct AscensionPathsState {
    pub tixiu: TiXiuTrack,
    pub soul: SoulSovereignTrack,
    pub xinmo: XinmoTrack,
}

/// `(max_hp_bonus, melee_dmg_bonus, armor_bonus, speed_delta)` from active V3.6 Body-Tempering & Pure Soul paths.
pub fn tixiu_and_soul_bonuses(world: &World, actor: Entity) -> (i32, i32, i32, i32) {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return (0, 0, 0, 0);
    }
    let Some(ap) = world.get_resource::<AscensionPathsState>() else {
        return (0, 0, 0, 0);
    };
    let tier = ap.tixiu.realm.tier() as i32;
    let burst = if ap.tixiu.unlatched_burst_turns > 0 { 1 } else { 0 };
    let hp_bonus = tier * 16;
    let dmg_bonus = tier * 3 + burst * 4 + (ap.soul.telekinetic_blades as i32) * 2;
    let armor_bonus = tier * 2;
    let speed_delta = if ap.tixiu.shackles_worn {
        -20
    } else if burst > 0 {
        25
    } else {
        0
    } + (ap.soul.soul_tier as i32) * 2;
    (hp_bonus, dmg_bonus, armor_bonus, speed_delta)
}

/// True when *Ti Xiu* Blood-Qi furnace (Realm 4+: Visceral Blood-Furnace) incinerates pill toxins, poison mist & hostile soul seizure.
pub fn tixiu_incinerates_poison_and_possession(world: &World, actor: Entity) -> bool {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return false;
    }
    world
        .get_resource::<AscensionPathsState>()
        .is_some_and(|ap| ap.tixiu.realm >= BodyTemperingRealm::VisceralBloodFurnace)
}

/// Gain crucible progress while training or fighting wearing 500 kg Black-Iron Shackles.
pub fn on_shackled_exertion(world: &mut World, attacker: Entity) {
    if world.get::<DirectPlayerControl>(attacker).is_none() {
        return;
    }
    let Some(mut ap) = world.get_resource_mut::<AscensionPathsState>() else { return };
    if ap.tixiu.shackles_worn {
        ap.tixiu.crucible_progress += 3;
        ap.tixiu.blood_vitality = (ap.tixiu.blood_vitality + 1).min(ap.tixiu.max_blood_vitality);
    }
}

/// Thunder lightning or Blood-Furnace Body-Saints shatter a Heart Demon's Social Masquerade.
pub fn apply_xinmo_counter_exposure(world: &mut World, target: Entity, is_thunder_or_blood_saint: bool) {
    if !is_thunder_or_blood_saint || species_of(world, target) != PlayableSpecies::HeartDemon {
        return;
    }
    if let Some(mut ap) = world.get_resource_mut::<AscensionPathsState>()
        && ap.xinmo.seized_body
    {
        ap.xinmo.masquerade = (ap.xinmo.masquerade - 25).max(0);
    }
}

/// Per-turn duration countdown for shackles burst, astral projection, and illusion domain.
pub fn tick_ascension_paths(world: &mut World) {
    let Some(mut ap) = world.get_resource_mut::<AscensionPathsState>() else { return };
    ap.tixiu.unlatched_burst_turns = ap.tixiu.unlatched_burst_turns.saturating_sub(1);
    ap.soul.astral_projection_turns = ap.soul.astral_projection_turns.saturating_sub(1);
    ap.soul.illusion_domain_turns = ap.soul.illusion_domain_turns.saturating_sub(1);
}

fn consume_one_inventory_item(world: &mut World, actor: Entity, ids: &[&str]) -> Option<String> {
    let inv = world.get::<Inventory>(actor)?.items.clone();
    for item_e in inv {
        if crate::storage_stacking::item_locked(world, item_e) {
            continue;
        }
        if let Some(kind) = world.get::<ItemKind>(item_e).map(|k| k.0.clone())
            && ids.contains(&kind.as_str())
        {
            if let Some(mut inv_mut) = world.get_mut::<Inventory>(actor) {
                inv_mut.items.retain(|e| *e != item_e);
            }
            world.despawn(item_e);
            return Some(kind);
        }
    }
    None
}

impl Simulation {
    pub fn ascension_paths(&self) -> &AscensionPathsState {
        self.world().resource::<AscensionPathsState>()
    }

    pub fn ascension_path_action(&mut self, act: AscensionPathAction) -> Result<String, String> {
        self.ascension_path_action_inner(act, true)
    }

    pub(crate) fn ascension_path_action_inner(&mut self, act: AscensionPathAction, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let day = (self.world().resource::<GameTime>().ticks / TICKS_PER_DAY) as u32 + 1;
        let is_xinmo = species_of(self.world(), player) == PlayableSpecies::HeartDemon;

        let msg = match act {
            AscensionPathAction::FeastBeastMeat => {
                let consumed = consume_one_inventory_item(
                    self.world_mut(),
                    player,
                    &[
                        "beast_core",
                        "ginseng_beast_broth",
                        "braised_spirit_carp",
                        "blood_tempering_pill",
                        "spirit_carp",
                        "lingzhi",
                        "meat_bun",
                    ],
                )
                .ok_or("Need unlocked beast meat, Spirit Carp, Lingzhi, Meat Bun, Broth, or Beast Core to fuel a flesh-feast.")?;
                let high_grade = matches!(
                    consumed.as_str(),
                    "beast_core" | "ginseng_beast_broth" | "blood_tempering_pill"
                );
                let (vit_gain, cp_gain) = if high_grade { (32, 38) } else { (20, 22) };
                self.world_mut().resource_mut::<GameTime>().ticks += 120;
                let (bv, max_bv, cp) = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.tixiu.blood_vitality = (ap.tixiu.blood_vitality + vit_gain).min(ap.tixiu.max_blood_vitality);
                    ap.tixiu.crucible_progress += cp_gain;
                    (ap.tixiu.blood_vitality, ap.tixiu.max_blood_vitality, ap.tixiu.crucible_progress)
                };
                format!("Devoured [{consumed}] in a raging flesh-feast (+{cp_gain} Crucible -> {cp}, Blood-Vitality {bv}/{max_bv}).")
            }
            AscensionPathAction::BoilingYaoBloodBath => {
                let essence = consume_one_inventory_item(
                    self.world_mut(),
                    player,
                    &["yao_blood_tub_essence", "blood_tempering_pill", "beast_core"],
                )
                .ok_or("Need unlocked Yao-Blood Essence, Blood-Tempering Pill, or Beast Core for a boiling blood bath.")?;
                let cp_gain = if essence == "yao_blood_tub_essence" { 75 } else { 55 };
                let strain = self
                    .world()
                    .get::<Health>(player)
                    .map_or(1, |h| (h.max * 15 / 100).max(1));
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = (h.current - strain).max(1);
                }
                self.world_mut().resource_mut::<GameTime>().ticks += 240;
                let cp = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.tixiu.blood_vitality = (ap.tixiu.blood_vitality + 15).min(ap.tixiu.max_blood_vitality);
                    ap.tixiu.crucible_progress += cp_gain;
                    ap.tixiu.crucible_progress
                };
                format!("Submerged in boiling [{essence}] bath (-{strain} HP strain, +{cp_gain} Crucible -> {cp}).")
            }
            AscensionPathAction::ToggleWeightedShackles => {
                let worn = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.tixiu.shackles_worn = !ap.tixiu.shackles_worn;
                    if !ap.tixiu.shackles_worn {
                        ap.tixiu.unlatched_burst_turns = 12;
                    }
                    ap.tixiu.shackles_worn
                };
                crate::cultivation::recompute_stats(self.world_mut(), player);
                if worn {
                    "Locked 500 kg Black-Iron Shackles onto ankles and wrists (-20 Speed, gains Crucible on combat!).".to_string()
                } else {
                    "Unlatched the 500 kg Shackles — explosive kinetic lightness surges (+25 Speed, +4 Dmg for 12 turns)!".to_string()
                }
            }
            AscensionPathAction::TemperInHazard(hazard) => {
                let now_tick = self.world().resource::<GameTime>().ticks;
                let (bv, last_tick) = {
                    let ap = self.world().resource::<AscensionPathsState>();
                    (ap.tixiu.blood_vitality, ap.tixiu.last_temper_tick)
                };
                if last_tick > 0 && now_tick < last_tick.saturating_add(80) {
                    let wait = last_tick.saturating_add(80) - now_tick;
                    return Err(format!("Sinews still smolder from crucible tempering — recover for {wait} more ticks first."));
                }
                let (hp_cur, hp_max) = self
                    .world()
                    .get::<Health>(player)
                    .map_or((10, 10), |h| (h.current, h.max.max(1)));
                if hp_cur * 100 / hp_max <= 35 {
                    return Err("Need >35% HP to endure a primordial crucible hazard.".to_string());
                }
                if bv < 15 {
                    return Err("Need at least 15 Blood-Vitality to temper inside a primordial hazard.".to_string());
                }
                let strain = (hp_max * 20 / 100).max(1);
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = (h.current - strain).max(1);
                }
                let cp = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.tixiu.blood_vitality -= 15;
                    ap.tixiu.crucible_progress += 48;
                    ap.tixiu.last_temper_tick = now_tick.max(1);
                    ap.tixiu.crucible_progress
                };
                format!(
                    "Tempered bone and viscera inside {} (-{strain} HP, +48 Crucible -> {cp}).",
                    hazard.label()
                )
            }
            AscensionPathAction::BreakthroughBodyRealm => {
                let (next, req, cp) = {
                    let ap = self.world().resource::<AscensionPathsState>();
                    let cur = ap.tixiu.realm;
                    (cur.next(), cur.required_crucible(), ap.tixiu.crucible_progress)
                };
                let next_realm = next.ok_or("You already stand at the summit of Shatter-Void Body God!")?;
                if cp < req {
                    return Err(format!("Crucible tempering incomplete ({cp}/{req}) for {}.", next_realm.label()));
                }
                let (hp_cur, hp_max_before) = self
                    .world()
                    .get::<Health>(player)
                    .map_or((10, 10), |h| (h.current, h.max.max(1)));
                if hp_cur * 100 / hp_max_before < 75 {
                    return Err("Recover past 75% HP before enduring the Marrow-Fire Body Breakthrough Trial.".to_string());
                }
                let cat_used = if next_realm.tier() >= 4 {
                    Some(
                        consume_one_inventory_item(
                            self.world_mut(),
                            player,
                            &["beast_core", "blood_tempering_pill", "marrow_pill", "yao_blood_tub_essence"],
                        )
                        .ok_or_else(|| {
                            format!(
                                "{} (Tier {}) requires an unlocked Beast Core, Blood-Tempering Pill, Marrow Pill, or Yao-Blood Essence.",
                                next_realm.label(),
                                next_realm.tier()
                            )
                        })?,
                    )
                } else {
                    None
                };
                let atk_before = self.world().get::<Combat>(player).map_or(0, |c| c.damage.max);
                let trial_dmg = (hp_max_before * 30 / 100).max(1);
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = (h.current - trial_dmg).max(1);
                }
                self.world_mut().resource_mut::<GameTime>().ticks += TICKS_PER_DAY;
                {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.tixiu.crucible_progress -= req;
                    ap.tixiu.realm = next_realm;
                    ap.tixiu.max_blood_vitality += 25;
                    ap.tixiu.blood_vitality = ap.tixiu.max_blood_vitality;
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                let hp_max_after = self.world().get::<Health>(player).map_or(hp_max_before, |h| h.max);
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = (h.max * 70 / 100).max(h.current);
                }
                let atk_after = self.world().get::<Combat>(player).map_or(atk_before, |c| c.damage.max);
                let cat_line = cat_used
                    .map(|c| format!("Catalyst refined: [{c}]"))
                    .unwrap_or_else(|| "Catalyst: pure iron will".to_string());
                self.world_mut()
                    .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                    .push_scene(crate::scene_popups::ScenePopupData {
                        kind: "breakthrough".to_string(),
                        icon: "body".to_string(),
                        title: format!("Body Forged: {}", next_realm.label()),
                        subtitle: format!("Ti Xiu Tier {} · Marrow-Fire Survived", next_realm.tier()),
                        flavor: "Bone snaps and reforms with thunderous crackle as molten vitality scours away mortal weakness."
                            .to_string(),
                        lines: vec![
                            format!("Max HP: {hp_max_before} -> {hp_max_after} (+{})", hp_max_after - hp_max_before),
                            format!("Melee Power: {atk_before} -> {atk_after} (+{})", atk_after - atk_before),
                            format!("Marrow-Fire Trial: -{trial_dmg} HP survived (stabilized at 70% HP)"),
                            cat_line,
                        ],
                        badges: vec!["Ti Xiu".to_string(), format!("Tier {}", next_realm.tier())],
                    });
                format!(
                    "Body-Tempering Breakthrough! Forged [{}] (survived -{trial_dmg} HP Marrow-Fire Trial; Max HP {hp_max_before}->{hp_max_after}).",
                    next_realm.label()
                )
            }
            AscensionPathAction::PunchAscensionThunder => {
                let cur = self.world().resource::<AscensionPathsState>().tixiu.realm;
                if cur < BodyTemperingRealm::UndyingMartialSaint {
                    return Err("Reach 8. Undying Martial Saint (or Shatter-Void) before punching through Ascension Thunder unshielded.".to_string());
                }
                {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.tixiu.realm = BodyTemperingRealm::ShatterVoidBodyGod;
                    ap.tixiu.blood_vitality = ap.tixiu.max_blood_vitality;
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                {
                    let mut imm = self.world_mut().resource_mut::<crate::immortal::ImmortalState>();
                    imm.ascended = true;
                }
                self.world_mut().resource_mut::<WorldState>().push_chronicle(
                    day,
                    "Ti Xiu Ascension",
                    "A rootless Martial Saint punched straight through the Nine-Heavens Tribulation barehanded!".to_string(),
                );
                "With a thunderous fist that cracks the sky, you shatter Ascension Thunder unshielded (Ti Xiu Immortal Ascension unlocked)!".to_string()
            }
            AscensionPathAction::RefineSoulSense => {
                let now_tick = self.world().resource::<GameTime>().ticks;
                let (cur_tier, last_tick) = {
                    let ap = self.world().resource::<AscensionPathsState>();
                    (ap.soul.soul_tier, ap.soul.last_refine_tick)
                };
                if cur_tier >= 6 {
                    return Err("Your Pure Soul Sovereign already stands at peak Tier 6/6!".to_string());
                }
                if last_tick > 0 && now_tick < last_tick.saturating_add(120) {
                    let wait = last_tick.saturating_add(120) - now_tick;
                    return Err(format!("Divine Sense still trembles — rest {wait} more ticks before refining again."));
                }
                let cat = consume_one_inventory_item(
                    self.world_mut(),
                    player,
                    &["soul_cleansing_incense", "spirit_stone"],
                );
                let (exp_gain, source_note) = if let Some(cid) = cat {
                    (45, format!("burned [{cid}]"))
                } else {
                    let cur_san = self
                        .world()
                        .get::<crate::persona_stats::PersonaStats>(player)
                        .map_or(100, |p| p.sanity);
                    if cur_san < 65 {
                        return Err("Need unlocked Soul-Cleansing Incense / Spirit Stone, or Sanity >= 65% to hone your soul bare.".to_string());
                    }
                    if let Some(mut ps) = self.world_mut().get_mut::<crate::persona_stats::PersonaStats>(player) {
                        ps.sanity = ps.sanity.saturating_sub(10);
                    }
                    (30, "endured bare mental scouring (-10 Sanity)".to_string())
                };
                self.world_mut().resource_mut::<GameTime>().ticks += 60;
                let req = soul_tier_required_exp(cur_tier);
                let (promoted, tier, soul_exp, sf, max_sf) = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.soul.soul_exp += exp_gain;
                    ap.soul.last_refine_tick = now_tick.saturating_add(60).max(1);
                    let mut promoted = false;
                    if ap.soul.soul_exp >= req && ap.soul.soul_tier < 6 {
                        ap.soul.soul_exp -= req;
                        ap.soul.soul_tier += 1;
                        ap.soul.max_soul_force += 18;
                        ap.soul.soul_force = ap.soul.max_soul_force;
                        promoted = true;
                    }
                    (
                        promoted,
                        ap.soul.soul_tier,
                        ap.soul.soul_exp,
                        ap.soul.soul_force,
                        ap.soul.max_soul_force,
                    )
                };
                if promoted {
                    if let Some(mut tp) = self.world_mut().get_mut::<ThreePaths>(player) {
                        tp.soul_stage = tp.soul_stage.max(tier);
                    }
                    crate::cultivation::recompute_stats(self.world_mut(), player);
                    self.world_mut()
                        .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                        .push_scene(crate::scene_popups::ScenePopupData {
                            kind: "breakthrough".to_string(),
                            icon: "soul".to_string(),
                            title: format!("Pure Soul Sovereign Tier {tier}/6"),
                            subtitle: "Divine Sense Ascends".to_string(),
                            flavor: "Your sea of consciousness stills like mirror-jade, expanding outward past flesh and stone."
                                .to_string(),
                            lines: vec![
                                format!("Soul-Force expanded to {sf}/{max_sf} (+18 Max)"),
                                format!("Refined via: {source_note}"),
                            ],
                            badges: vec!["Pure Soul".to_string(), format!("Tier {tier}/6")],
                        });
                    format!("Pure Soul Sovereign ascended to Tier {tier}/6 ({source_note}, Soul-Force {sf}/{max_sf})!")
                } else {
                    format!("Refined Divine Sense ({source_note}, +{exp_gain} Soul EXP -> {soul_exp}/{req} toward Tier {}/6).", cur_tier + 1)
                }
            }
            AscensionPathAction::BreakthroughSoulTier => {
                let (cur_tier, cur_exp) = {
                    let ap = self.world().resource::<AscensionPathsState>();
                    (ap.soul.soul_tier, ap.soul.soul_exp)
                };
                if cur_tier >= 6 {
                    return Err("Your Pure Soul Sovereign already stands at peak Tier 6/6!".to_string());
                }
                let req = soul_tier_required_exp(cur_tier);
                if cur_exp < req {
                    return Err(format!(
                        "Soul EXP incomplete ({cur_exp}/{req}) for Pure Soul Sovereign Tier {}/6.",
                        cur_tier + 1
                    ));
                }
                let (tier, sf, max_sf) = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.soul.soul_exp -= req;
                    ap.soul.soul_tier += 1;
                    ap.soul.max_soul_force += 18;
                    ap.soul.soul_force = ap.soul.max_soul_force;
                    (ap.soul.soul_tier, ap.soul.soul_force, ap.soul.max_soul_force)
                };
                if let Some(mut tp) = self.world_mut().get_mut::<ThreePaths>(player) {
                    tp.soul_stage = tp.soul_stage.max(tier);
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_SOUL_ART_USED);
                self.world_mut()
                    .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                    .push_scene(crate::scene_popups::ScenePopupData {
                        kind: "breakthrough".to_string(),
                        icon: "soul".to_string(),
                        title: format!("Pure Soul Sovereign Tier {tier}/6"),
                        subtitle: "Divine Sense Ascends".to_string(),
                        flavor: "Your sea of consciousness stills like mirror-jade, expanding outward past flesh and stone."
                            .to_string(),
                        lines: vec![
                            format!("Soul-Force: {sf}/{max_sf} (+18 Max)"),
                            format!("Orbiting Blade Limit: {} Spirit-Blades", (1 + tier).min(6)),
                            format!("Divine Sense Stage: Tier {tier}/6"),
                        ],
                        badges: vec!["Pure Soul".to_string(), format!("Tier {tier}/6")],
                    });
                format!("Pure Soul Sovereign ascended to Tier {tier}/6 (Soul-Force {sf}/{max_sf})!")
            }
            AscensionPathAction::AstralNightProjection => {
                {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.soul.astral_projection_turns = 20;
                    ap.soul.soul_force = (ap.soul.soul_force + 12).min(ap.soul.max_soul_force);
                }
                // Unlock NPC hidden motives/secret lore via Astral Sight.
                let visible_npcs: Vec<u64> = self
                    .world()
                    .iter_entities()
                    .filter(|e| e.get::<DirectPlayerControl>().is_none() && e.get::<CreatureKind>().is_some() && e.get::<Dead>().is_none())
                    .filter_map(|e| e.get::<StableId>().map(|s| s.0))
                    .collect();
                let mut know = self.world_mut().resource_mut::<crate::knowledge::NpcKnowledge>();
                for sid in &visible_npcs {
                    know.unlock(StableId(*sid), u16::MAX);
                }
                format!(
                    "Projected Astral Yin-Soul for 20 turns (unlocked secrets on {} nearby souls).",
                    visible_npcs.len()
                )
            }
            AscensionPathAction::CastIllusionDomain => {
                let sf = self.world().resource::<AscensionPathsState>().soul.soul_force;
                if sf < 8 {
                    return Err("Need 8 Soul-Force to unfurl an Illusion Domain.".to_string());
                }
                let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                ap.soul.soul_force -= 8;
                ap.soul.illusion_domain_turns = 12;
                "Mind-Maze Illusion Domain unfurled for 12 turns! Foes lose sight inside lotus phantoms.".to_string()
            }
            AscensionPathAction::FormTelekineticBladeArray => {
                let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                let target_blades = (1 + ap.soul.soul_tier).min(6);
                ap.soul.telekinetic_blades = target_blades;
                format!(
                    "Divine Sense lifts a {target_blades}-Blade Telekinetic Flying Array (+{} ranged/melee sword damage)!",
                    target_blades * 2
                )
            }
            AscensionPathAction::WhisperHostFlaw => {
                let (ero, obs) = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    let gain = if ap.xinmo.host_obsession >= 50 { 28 } else { 20 };
                    ap.xinmo.erosion = (ap.xinmo.erosion + gain).min(100);
                    ap.soul.soul_force = (ap.soul.soul_force + 10).min(ap.soul.max_soul_force);
                    (ap.xinmo.erosion, ap.xinmo.host_obsession)
                };
                format!("Whispered into {}'s obsession ({obs}%) & pill toxicity (Mind-Sea Erosion {ero}%).", self.ascension_paths().xinmo.host_name)
            }
            AscensionPathAction::EnterMindSea => {
                if self.ascension_paths().xinmo.in_mind_sea {
                    return Err("Already inside the Mind-Sea Arena!".to_string());
                }
                let player_pos = self.player_pos().ok_or("Nowhere to stand.")?;
                let _ = player_pos;
                // Snapshot current outer site cleanly before entering Mind-Sea chamber.
                let companions: Vec<Entity> = {
                    let mut q = self.world_mut().query_filtered::<Entity, With<Companion>>();
                    q.iter(self.world()).collect()
                };
                let mut travellers = BTreeSet::from([player]);
                for member in std::iter::once(player).chain(companions.iter().copied()) {
                    travellers.insert(member);
                    if let Some(inv) = self.world().get::<Inventory>(member) {
                        travellers.extend(inv.items.iter().copied());
                    }
                    if let Some(body) = self.world().get::<Body>(member) {
                        travellers.extend(body.equipped());
                    }
                }
                let mut staying: Vec<(u64, Entity)> = self
                    .world_mut()
                    .query::<(Entity, &StableId)>()
                    .iter(self.world())
                    .filter(|(e, _)| !travellers.contains(e))
                    .map(|(e, id)| (id.0, e))
                    .collect();
                staying.sort();
                let active_entities: Vec<EntitySave> = staying.iter().map(|(id, e)| save_entity(self.world(), *id, *e)).collect();
                for (_, e) in &staying {
                    self.world_mut().despawn(*e);
                }
                let old_map = self.world().resource::<TileMap>().clone();
                let active_explored = tileset_rows(&self.world().resource::<PlayerVision>().explored, &old_map);
                let active_surfaces = std::mem::take(&mut *self.world_mut().resource_mut::<SurfaceMap>());
                let old_dungeon = self.world().resource::<Dungeon>().clone();
                let snap = SiteSnapshot {
                    biome: self.world().resource::<ActiveBiome>().0.clone(),
                    zone_name: self.world().resource::<ZoneName>().0.clone(),
                    dungeon: old_dungeon,
                    active_map: old_map.to_ascii(),
                    active_explored,
                    active_entities,
                    active_surfaces,
                };
                {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.xinmo.in_mind_sea = true;
                    ap.xinmo.return_pos = Some(player_pos);
                    ap.xinmo.saved_outer_snapshot = Some(Box::new(snap));
                }
                let reg = self.content().clone();
                let mind_biome = reg
                    .biomes
                    .get("mind_sea_arena")
                    .cloned()
                    .ok_or("Missing `mind_sea_arena` biome.")?;
                let layout = floor_layout(&mind_biome, self.seed() ^ 0x511D_5EA1, 0, 1);
                {
                    let w = self.world_mut();
                    w.insert_resource(ActiveBiome("mind_sea_arena".to_string()));
                    w.insert_resource(ZoneName("Inner Mind-Sea Consciousness".to_string()));
                    w.insert_resource(Dungeon {
                        floor: 0,
                        total: 1,
                        cleared: false,
                        stored: Vec::new(),
                        biomes: vec!["mind_sea_arena".to_string()],
                        zone_names: vec!["Inner Mind-Sea Consciousness".to_string()],
                        seed_offset: 0x511D_5EA1,
                        cleared_at_tick: None,
                        last_surface_tick: None,
                        refresh_cycle: 0,
                    });
                    w.insert_resource(layout.map.clone());
                }
                let entry = layout.rooms.first().map_or_else(|| GridPos::new(4, 4), |r| r.center());
                let foe_spot = layout.rooms.last().map_or_else(|| GridPos::new(entry.x + 3, entry.y), |r| r.center());
                if let Ok(mut pem) = self.world_mut().get_entity_mut(player) {
                    pem.insert((entry, AutoTravel(None), Intent(None)));
                }
                for (i, c) in companions.iter().enumerate() {
                    if let Ok(mut cem) = self.world_mut().get_entity_mut(*c) {
                        cem.insert(GridPos::new(entry.x + (i as i32) + 1, entry.y));
                    }
                }
                let foe_id = if is_xinmo { "natal_soul_avatar" } else { "heart_demon_shadow" };
                if let Ok(foe) = self.spawn_creature(foe_id, foe_spot, false)
                    && is_xinmo
                {
                    let erosion = self.ascension_paths().xinmo.erosion;
                    if let Some(mut hp) = self.world_mut().get_mut::<Health>(foe) {
                        let mult = (100 - erosion / 2).clamp(35, 100);
                        hp.max = (hp.max * mult / 100).max(12);
                        hp.current = hp.max;
                    }
                }
                {
                    let mut pv = self.world_mut().resource_mut::<PlayerVision>();
                    pv.explored = TileSet::for_map(&layout.map);
                }
                self.refresh_vision();
                if is_xinmo {
                    "Descended into the Host's Mind-Sea Arena! Slay the Natal Soul Avatar (or erode to 85%+) to seize their life!".to_string()
                } else {
                    "Meditated inward into your own Mind-Sea Arena! Slay your Heart-Demon Shadow to purify your Dao-heart.".to_string()
                }
            }
            AscensionPathAction::ConquerOrExitMindSea => {
                if !self.ascension_paths().xinmo.in_mind_sea {
                    return Err("You are not currently inside a Mind-Sea Arena.".to_string());
                }
                let guard_id = if is_xinmo { "natal_soul_avatar" } else { "heart_demon_shadow" };
                let foe_alive = self
                    .world()
                    .iter_entities()
                    .any(|e| e.get::<Dead>().is_none() && e.get::<CreatureKind>().is_some_and(|k| k.0 == guard_id));
                let erosion = self.ascension_paths().xinmo.erosion;
                if is_xinmo && foe_alive && erosion < 85 {
                    return Err("Defeat the Host's Natal Soul Avatar (or push Erosion >= 85%) to seize the vessel!".to_string());
                }
                if !is_xinmo && foe_alive {
                    return Err("Defeat your Heart-Demon Shadow before closing the Mind-Sea!".to_string());
                }

                // Despawn any remaining arena creatures before restoring outer snapshot cleanly.
                let arena_folks: Vec<Entity> = self
                    .world_mut()
                    .query_filtered::<Entity, (With<CreatureKind>, Without<DirectPlayerControl>, Without<Companion>)>()
                    .iter(self.world())
                    .collect();
                for e in arena_folks {
                    self.world_mut().despawn(e);
                }
                let (ret_pos, snap) = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    (ap.xinmo.return_pos.take(), ap.xinmo.saved_outer_snapshot.take())
                };
                if let Some(s) = snap {
                    let rows: Vec<&str> = s.active_map.iter().map(String::as_str).collect();
                    let map = TileMap::from_ascii(&rows);
                    let explored = rows_to_tileset(&s.active_explored, &map);
                    let w = self.world_mut();
                    w.insert_resource(ActiveBiome(s.biome));
                    w.insert_resource(ZoneName(s.zone_name));
                    w.insert_resource(s.dungeon);
                    w.insert_resource(map.clone());
                    w.insert_resource(s.active_surfaces);
                    spawn_entities(w, &s.active_entities);
                    w.resource_mut::<PlayerVision>().explored = explored;
                    let safe_pos = ret_pos
                        .filter(|p| map.in_bounds(*p) && map.get(*p).is_walkable())
                        .or_else(|| map.find(Tile::StairsUp))
                        .or_else(|| map.iter().find(|(_, t)| t.is_walkable()).map(|(p, _)| p))
                        .unwrap_or_else(|| GridPos::new(map.width() / 2, map.height() / 2));
                    if let Ok(mut pem) = w.get_entity_mut(player) {
                        pem.insert((safe_pos, AutoTravel(None), Intent(None)));
                    }
                }
                let host_realm = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.xinmo.in_mind_sea = false;
                    if is_xinmo {
                        ap.xinmo.seized_body = true;
                        ap.xinmo.masquerade = 92;
                    }
                    ap.xinmo.host_realm.clone()
                };
                if is_xinmo {
                    let has_realm = self.content().realms.contains_key(&host_realm);
                    if has_realm && let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                        c.realm = host_realm.clone();
                    }
                    crate::cultivation::recompute_stats(self.world_mut(), player);
                    self.refresh_vision();
                    format!("Natal Soul shattered! You seize the host vessel & {host_realm} cultivation (Social Masquerade 92%)!")
                } else {
                    if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(player) {
                        c.heart_demon = c.heart_demon.saturating_sub(35);
                        c.breakthrough_aid += 10;
                    }
                    self.refresh_vision();
                    "Mind-Sea purified! Cleared -35 Heart Demon and gained +10% breakthrough insight.".to_string()
                }
            }
            AscensionPathAction::MaintainMasquerade => {
                let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                ap.xinmo.masquerade = (ap.xinmo.masquerade + 22).min(100);
                format!("Smoothed mortal expressions & Qi veil (Social Masquerade {}%).", ap.xinmo.masquerade)
            }
            AscensionPathAction::PlantDemonSeed => {
                let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                if ap.xinmo.demon_seeds >= 5 {
                    return Err("Maximum 5 Dormant Demon-Seeds can be anchored concurrently.".to_string());
                }
                ap.xinmo.demon_seeds += 1;
                format!("Planted a hidden Xinmo Demon-Seed in a passing disciple ({}/5 anchored).", ap.xinmo.demon_seeds)
            }
            AscensionPathAction::BodyHopDemonSeed => {
                let left = {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    if ap.xinmo.demon_seeds == 0 {
                        return Err("No dormant Demon-Seeds planted to escape into!".to_string());
                    }
                    ap.xinmo.demon_seeds -= 1;
                    ap.xinmo.seized_body = true;
                    ap.xinmo.masquerade = 85;
                    ap.xinmo.demon_seeds
                };
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = h.max;
                }
                format!("Body-hopped through a dormant Demon-Seed into a fresh vessel! ({left} seeds left, full HP, 85% Masquerade).")
            }
            AscensionPathAction::ContinueAsHeartDemon => {
                self.world_mut().entity_mut(player).insert(NonHumanState::new(PlayableSpecies::HeartDemon));
                if let Some(mut app) = self.world_mut().get_mut::<Appearance>(player) {
                    app.sprite = Some(PlayableSpecies::HeartDemon.default_sprite().to_string());
                }
                {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.xinmo.seized_body = true;
                    ap.xinmo.masquerade = 80;
                    ap.xinmo.erosion = 100;
                }
                if let Some(mut h) = self.world_mut().get_mut::<Health>(player) {
                    h.current = h.max;
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
                "Your victorious Heart Demon takes over the vessel — continue the Dao path as an awakened Xinmo!".to_string()
            }
        };

        if matches!(
            act,
            AscensionPathAction::RefineSoulSense
                | AscensionPathAction::BreakthroughSoulTier
                | AscensionPathAction::FormTelekineticBladeArray
                | AscensionPathAction::AstralNightProjection
                | AscensionPathAction::CastIllusionDomain
        ) {
            crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_SOUL_ART_USED);
        } else {
            crate::tutorial::tick_tutorial(self.world_mut());
        }
        if record {
            self.push_replay(ReplayCommand::AscensionPath(act));
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Active chunked Body-Tempering (*Ti Xiu*) stance cultivation (`1`, `1 Day`, `7 Days`, or `Until Bottleneck`).
    /// Advances real world turns inside a single `ReplayCommand::CultivateBodyChunk`.
    pub fn cultivate_body_chunk(&mut self, max_turns: u32) -> Result<String, String> {
        self.cultivate_body_chunk_inner(max_turns, true)
    }

    pub(crate) fn cultivate_body_chunk_inner(&mut self, max_turns: u32, record_replay: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if let Some(enemy) = crate::cultivation::hostile_in_view(self.world_mut(), player) {
            return Err(format!("Cannot train body stance with {enemy} in sight!"));
        }
        let (realm, cp_start, req, bv_start, shackles) = {
            let ap = self.world().resource::<AscensionPathsState>();
            (
                ap.tixiu.realm,
                ap.tixiu.crucible_progress,
                ap.tixiu.realm.required_crucible(),
                ap.tixiu.blood_vitality,
                ap.tixiu.shackles_worn,
            )
        };
        if realm == BodyTemperingRealm::ShatterVoidBodyGod {
            return Err("You already stand at the summit of Shatter-Void Body God!".to_string());
        }
        if cp_start >= req {
            return Err(format!(
                "Crucible bottleneck reached ({cp_start}/{req}) — click ★ Body Realm Breakthrough!"
            ));
        }

        let player_pos = self.player_pos().unwrap_or(GridPos::new(0, 0));
        let on_fire = self
            .world()
            .resource::<SurfaceMap>()
            .get(player_pos)
            .is_some_and(|c| c.kind == crate::surfaces::SurfaceKind::Fire);
        let near_forge = {
            let mut found = on_fire;
            if !found {
                let mut q = self.world_mut().query::<(&GridPos, &PlacedFurniture)>();
                for (gp, pf) in q.iter(self.world()) {
                    if gp.chebyshev(player_pos) <= 1
                        && matches!(
                            pf.def_id.as_str(),
                            "cooking_hearth" | "medicinal_bath_tub" | "smelting_furnace" | "smithing_anvil"
                        )
                    {
                        found = true;
                        break;
                    }
                }
            }
            found
        };
        let shackles_bonus = if shackles { 1 } else { 0 };
        let forge_bonus = if near_forge { 1 } else { 0 };
        let per_tick_cp = 1 + shackles_bonus + forge_bonus;

        let ticks_start = self.world().resource::<GameTime>().ticks;
        let saved_replay = self.take_replay_log();
        let steps = max_turns.clamp(1, 2500);
        let mut ran = 0u32;
        let mut stop_reason = "completed";

        for i in 0..steps {
            let Some(p) = self.player() else {
                stop_reason = "lost protagonist";
                break;
            };
            if self.world().get::<Dead>(p).is_some() {
                stop_reason = "fallen";
                break;
            }
            if steps > 1 && crate::cultivation::hostile_in_view(self.world_mut(), p).is_some() {
                stop_reason = "hostile spotted!";
                break;
            }
            let cur_cp = self.world().resource::<AscensionPathsState>().tixiu.crucible_progress;
            if steps > 1 && cur_cp >= req {
                stop_reason = "crucible bottleneck reached — ready for Body Breakthrough!";
                break;
            }
            let hp_low = self
                .world()
                .get::<Health>(p)
                .is_some_and(|h| h.current * 100 / h.max.max(1) <= 30);
            if steps > 1 && hp_low {
                stop_reason = "flesh exhausted (<=30% HP) — rest or feast";
                break;
            }

            self.submit(crate::Action::Wait);
            let _ = self.advance_until_input();
            ran += 1;
            let turn_n = i + 1;

            if turn_n % 12 == 0 || (steps == 1 && i == 0) {
                let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                ap.tixiu.crucible_progress += per_tick_cp;
            }
            if turn_n % 16 == 0 {
                {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.tixiu.blood_vitality = (ap.tixiu.blood_vitality + 1).min(ap.tixiu.max_blood_vitality);
                }
                if let Some(p_now) = self.player() {
                    crate::skills::practice(self.world_mut(), p_now, crate::skills::SkillId::ScarBody, 1);
                }
            }
            if turn_n % 24 == 0
                && let Some(p_now) = self.player()
                && let Some(mut h) = self.world_mut().get_mut::<Health>(p_now)
            {
                let floor_hp = (h.max * 30 / 100).max(4).min(h.max.max(1));
                h.current = (h.current - 1).max(floor_hp);
            }
        }
        self.restore_replay_log(saved_replay);

        let (cp_end, bv_end) = {
            let ap = self.world().resource::<AscensionPathsState>();
            (ap.tixiu.crucible_progress, ap.tixiu.blood_vitality)
        };
        let cp_gain = cp_end - cp_start;
        let bv_gain = bv_end - bv_start;
        let ticks_elapsed = self.world().resource::<GameTime>().ticks.saturating_sub(ticks_start);
        let days = ticks_elapsed / TICKS_PER_DAY;
        crate::tutorial::tick_tutorial(self.world_mut());
        if record_replay {
            self.push_replay(ReplayCommand::CultivateBodyChunk(max_turns));
        }
        if cp_gain > 0 {
            let ppos = self.player_pos().unwrap_or(player_pos);
            self.world_mut()
                .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                .push_floating(ppos, format!("Crucible +{cp_gain}"), "body");
        }
        let mut bonuses = Vec::new();
        if shackles {
            bonuses.push("Shackles +1");
        }
        if near_forge {
            bonuses.push("Forge/Bath +1");
        }
        let bonus_note = if bonuses.is_empty() {
            String::new()
        } else {
            format!(" ({})", bonuses.join(", "))
        };
        let msg = if days > 0 {
            format!("Trained Body Stance {days}d ({ran}t): Crucible +{cp_gain} ({cp_end}/{req}), Vitality {bv_gain:+}{bonus_note} [{stop_reason}]")
        } else {
            format!("Trained Body Stance {ran}t: Crucible +{cp_gain} ({cp_end}/{req}), Vitality {bv_gain:+}{bonus_note} [{stop_reason}]")
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Active chunked Pure Soul & Mind-Sea contemplation (`1`, `1 Day`, `7 Days`, or `Until Bottleneck`).
    /// Advances real world turns inside a single `ReplayCommand::CultivateSoulChunk`.
    pub fn cultivate_soul_chunk(&mut self, max_turns: u32) -> Result<String, String> {
        self.cultivate_soul_chunk_inner(max_turns, true)
    }

    pub(crate) fn cultivate_soul_chunk_inner(&mut self, max_turns: u32, record_replay: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        if let Some(enemy) = crate::cultivation::hostile_in_view(self.world_mut(), player) {
            return Err(format!("Cannot contemplate the Mind-Sea with {enemy} in sight!"));
        }
        let (tier, exp_start, sf_start) = {
            let ap = self.world().resource::<AscensionPathsState>();
            (ap.soul.soul_tier, ap.soul.soul_exp, ap.soul.soul_force)
        };
        if tier >= 6 {
            return Err("Your Pure Soul Sovereign already stands at peak Tier 6/6!".to_string());
        }
        let req = soul_tier_required_exp(tier);
        if exp_start >= req {
            return Err(format!(
                "Soul Tier bottleneck reached ({exp_start}/{req}) — click ★ Soul Sovereign Breakthrough!"
            ));
        }

        let is_xinmo = species_of(self.world(), player) == PlayableSpecies::HeartDemon;
        let player_pos = self.player_pos().unwrap_or(GridPos::new(0, 0));
        let on_vein = self
            .world()
            .resource::<SurfaceMap>()
            .get(player_pos)
            .is_some_and(|c| c.kind == crate::surfaces::SurfaceKind::SpiritVein);
        let near_sanctum = {
            let mut found = on_vein;
            if !found {
                let mut q = self.world_mut().query::<(&GridPos, &PlacedFurniture)>();
                for (gp, pf) in q.iter(self.world()) {
                    if gp.chebyshev(player_pos) <= 1
                        && matches!(pf.def_id.as_str(), "ancestral_altar" | "dao_bookshelf" | "jade_meditation_bed")
                    {
                        found = true;
                        break;
                    }
                }
            }
            found
        };
        let sanctum_bonus = if near_sanctum { 1 } else { 0 };
        let per_tick_exp = 1 + sanctum_bonus;

        let ticks_start = self.world().resource::<GameTime>().ticks;
        let saved_replay = self.take_replay_log();
        let steps = max_turns.clamp(1, 2500);
        let mut ran = 0u32;
        let mut stop_reason = "completed";

        for i in 0..steps {
            let Some(p) = self.player() else {
                stop_reason = "lost protagonist";
                break;
            };
            if self.world().get::<Dead>(p).is_some() {
                stop_reason = "fallen";
                break;
            }
            if steps > 1 && crate::cultivation::hostile_in_view(self.world_mut(), p).is_some() {
                stop_reason = "hostile spotted!";
                break;
            }
            let cur_exp = self.world().resource::<AscensionPathsState>().soul.soul_exp;
            if steps > 1 && cur_exp >= req {
                stop_reason = "Soul bottleneck reached — ready for Soul Sovereign Breakthrough!";
                break;
            }
            let low_san = self
                .world()
                .get::<crate::persona_stats::PersonaStats>(p)
                .is_some_and(|ps| ps.sanity <= 30);
            if steps > 1 && low_san {
                stop_reason = "Mind-Sea fatigued (<=30% Sanity)";
                break;
            }

            self.submit(crate::Action::Wait);
            let _ = self.advance_until_input();
            ran += 1;
            let turn_n = i + 1;

            if turn_n % 14 == 0 || (steps == 1 && i == 0) {
                let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                ap.soul.soul_exp += per_tick_exp;
            }
            if turn_n % 10 == 0 {
                let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                ap.soul.soul_force = (ap.soul.soul_force + 1).min(ap.soul.max_soul_force);
            }
            if turn_n % 48 == 0 {
                if let Some(p_now) = self.player() {
                    if let Some(mut ps) = self.world_mut().get_mut::<crate::persona_stats::PersonaStats>(p_now) {
                        ps.sanity = ps.sanity.saturating_sub(1).max(30);
                    }
                    crate::skills::practice(self.world_mut(), p_now, crate::skills::SkillId::HeartCalm, 1);
                }
                if is_xinmo {
                    let mut ap = self.world_mut().resource_mut::<AscensionPathsState>();
                    ap.xinmo.erosion = (ap.xinmo.erosion + 1).min(100);
                }
            }
        }
        self.restore_replay_log(saved_replay);

        let (exp_end, sf_end) = {
            let ap = self.world().resource::<AscensionPathsState>();
            (ap.soul.soul_exp, ap.soul.soul_force)
        };
        let exp_gain = exp_end - exp_start;
        let sf_gain = sf_end - sf_start;
        let ticks_elapsed = self.world().resource::<GameTime>().ticks.saturating_sub(ticks_start);
        let days = ticks_elapsed / TICKS_PER_DAY;
        if ran > 0 {
            crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_SOUL_ART_USED);
        }
        if record_replay {
            self.push_replay(ReplayCommand::CultivateSoulChunk(max_turns));
        }
        if exp_gain > 0 {
            let ppos = self.player_pos().unwrap_or(player_pos);
            self.world_mut()
                .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                .push_floating(ppos, format!("Soul +{exp_gain}"), "soul");
        }
        let bonus_note = if near_sanctum { " (Sanctum +1)" } else { "" };
        let msg = if days > 0 {
            format!("Contemplated Mind-Sea {days}d ({ran}t): Soul EXP +{exp_gain} ({exp_end}/{req}), Force {sf_gain:+}{bonus_note} [{stop_reason}]")
        } else {
            format!("Contemplated Mind-Sea {ran}t: Soul EXP +{exp_gain} ({exp_end}/{req}), Force {sf_gain:+}{bonus_note} [{stop_reason}]")
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
