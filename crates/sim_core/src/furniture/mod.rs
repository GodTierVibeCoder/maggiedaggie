//! V4.2 Living Furniture, Pre-Furnished Regional Interiors, Booby-Trapped Chests,
//! Concealed Basement Trapdoors, Town Sandbox Theft/Tickets, and Harvestable Resource Nodes.

pub mod spawn;
pub mod homestead;
pub mod actions;

pub use spawn::{
    assign_settlement_schedules, populate_floor_architecture, populate_resource_nodes,
    populate_wildlife_and_microlife, spawn_furniture, spawn_harvest_node,
};
pub use homestead::{
    tick_harvest_node_regrowth, tick_homestead_and_chores, tick_wildlife_ai, try_bump_open_door,
};
pub use actions::{damage_destructible_furniture, is_destructible_furniture, is_protected_furniture_id};

use crate::components::{HarvestableNode, ItemInstance, PlacedFurniture};
use crate::content::{ContentRegistry, FurnitureCategory};
use crate::dungeon::floor_layout;
use crate::grid::{GridPos, Tile};
use crate::mapgen::GeneratedMap;
use crate::rng::{SimRng, streams};
use crate::worldgen::ClimateProvince;
use bevy_ecs::prelude::{Resource, World};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FurnitureAction {
    ToggleDoor,
    OpenChest,
    InspectStorage,
    DisarmTrap,
    RigTrap,
    RestBed,
    SoakBath,
    EnterTrapdoor,
    ExitBasement,
    ClaimWithTicket,
    StealOrSmash,
    SmashProp,
    TrainStoneLock,
    PrayAtAltar,
    TouchHeartMirror,
    ChannelSpiritPillar,
    CleanseAndRingBell,
    KneelIncenseBrazier,
    SweepStepDebris,
    ReadDirectorySignpost,
    InspectBulletinBoard,
    StrikeBookOfLifeAndDeath,
    MuffleAlarmGong,
    RingAlarmGong,
    UnlockWithKey,
    RestyleAtMirror,
    StepThroughCelestialGate,
    DefyCelestialGate,
    ComprehendAscensionStele,
    VandalizeAscensionStele,
    BuyTeahouseTabloid,
    ConsultWeatherBookie,
    InvokeRainstormRitual,
    TemperAtGravityStele,
    LootYaochiPeachTree,
    LootBaguaPillFurnace,
    InspectAscensionPool,
    OpenFengshenStele,
    OpenClanTrialAltar,
    InspectFieldLedger,
    TriggerAscensionRelay,
    DecodeArrayNode,
    SmashArrayNode,
    TriggerSetPiece,
    InheritanceAcceptForbidden,
    InheritanceCopyRubbing,
    InheritancePlunderRelic,
    PlantHerbBed,
    TendHerbBed,
    InfuseHerbBed,
    FeedKoiPond,
    DisplayRelic,
    TrainAtDummy,
    RestAtCampfire,
    CookWithHeavenlyFlame,
    EnterGuPitMatch,
    EnterGuPitMatchSpiked,
    BottleMengPoSoup,
    SpilledSleeveReincarnate,
    SixPathsReincarnate,
    EnterAuctionHall,
    ExitAuctionHall,
    OpenAuctionPodium,
    ReadLoreInscription,
    TogglePalaceLongqiLantern,
    InspectPalaceArchive,
    ExitJadePalace,
    SipLongjingTea,
    SipBambooWine,
    SipSorghumLiquor,
    TavernDrinkingDuel,
    HurlFurniture,
    StorytellerListen,
    StorytellerPraise,
    StorytellerSmear,
    StorytellerLegend,
    EnterWulinPeak,
    ExitWulinPeak,
    WulinBanquetSpotPoison,
    WulinBanquetToast,
    WulinBanquetExpose,
    WulinDaoDebate,
    WulinCloudDuel,
    WulinClaimFiveGreats(u8),
    PlayWeiqiMatch,
    PlayMoonlitGuqinDuet,
    CarveCliffPoem,
    AdmireCliffPoem,
    ReleaseSkyLantern,
    QingmingTombOffering,
    MidAutumnMoonToast,
    GhostMarketTrade(u8),
    CarveInheritanceCave,
    ClaimInheritanceCave,
}

/// Persistent planted herb plot inside a sect/dongfu `spirit_herb_bed`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HerbPlot {
    pub pos: GridPos,
    pub herb_id: String,
    #[serde(default)]
    pub growth: u8,
    #[serde(default)]
    pub tended_today: bool,
    #[serde(default)]
    pub spirit_infused: bool,
}

/// Persistent buried spirit-wine jar aging in a Dongfu cellar (`10yr -> 30yr -> 50yr -> 100yr`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuriedWineJar {
    pub id: u64,
    pub label: String,
    pub buried_day: u32,
    #[serde(default)]
    pub dilation_bonus_days: u32,
}

impl BuriedWineJar {
    pub fn years_aged(&self, cur_day: u32) -> u32 {
        // Accelerated cultivation cellar aging: 10 game days = 1 cellar year (fun in play!).
        (cur_day.saturating_sub(self.buried_day) + self.dilation_bonus_days) / 10
    }

    pub fn tier_label(&self, cur_day: u32) -> &'static str {
        match self.years_aged(cur_day) {
            0..=9 => "Young Spirit Wine",
            10..=29 => "10-Yr Amber Vintage",
            30..=49 => "30-Yr Jade Bouquet",
            50..=99 => "50-Yr Core-Nectar",
            _ => "100-Yr Immortal Nectar",
        }
    }
}

/// Persistent cozy homesteading progress across herb beds, koi ponds, relic racks, wine jars, and sparring.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HomesteadState {
    #[serde(default)]
    pub herb_plots: Vec<HerbPlot>,
    #[serde(default)]
    pub koi_harmony: u32,
    #[serde(default)]
    pub displayed_relics: Vec<String>,
    #[serde(default)]
    pub sparring_sessions: u32,
    #[serde(default)]
    pub buried_wines: Vec<BuriedWineJar>,
    #[serde(default)]
    pub next_wine_id: u64,
}

fn mat_ramp_tag(reg: &ContentRegistry, mat_id: &str) -> Vec<String> {
    reg.materials
        .get(mat_id)
        .and_then(|m| m.mat_ramp)
        .map_or_else(Vec::new, |r| vec![format!("mat_ramp_{r}")])
}

/// Returns `true` when `pf` is a closed, unlocked `Door` furniture piece that actors can bump open.
pub fn is_unlocked_closed_door(reg: &ContentRegistry, pf: &PlacedFurniture) -> bool {
    pf.closed && !pf.locked && reg.furniture.get(&pf.def_id).is_some_and(|d| d.category == FurnitureCategory::Door)
}

/// Sprite tags for `PlacedFurniture` (material tinting + open door override) and `HarvestableNode`.
pub fn sprite_tags_for_furniture(reg: &ContentRegistry, pf: &PlacedFurniture) -> Vec<String> {
    mat_ramp_tag(reg, &pf.material)
}

pub fn sprite_tags_for_material_item(reg: &ContentRegistry, inst: Option<&ItemInstance>, kind_id: &str) -> Vec<String> {
    if let Some(mat_id) = inst.and_then(|i| i.material_id.as_deref()) {
        return mat_ramp_tag(reg, mat_id);
    }
    if let Some(def) = reg.items.get(kind_id)
        && (kind_id == "timber_plank"
            || kind_id == "cut_stone_block"
            || kind_id == "metal_ingot"
            || kind_id == "cloth_bolt"
            || kind_id == "polished_jade_slab"
            || kind_id == "furniture_kit"
            || kind_id == "raw_timber_log"
            || kind_id == "raw_bamboo_culm"
            || kind_id == "raw_stone_chunk"
            || kind_id == "raw_jade_boulder"
            || kind_id == "raw_spirit_silk")
    {
        return mat_ramp_tag(reg, &def.material);
    }
    Vec::new()
}

pub fn sprite_tags_for_harvest_node(reg: &ContentRegistry, hn: &HarvestableNode) -> Vec<String> {
    mat_ramp_tag(reg, &hn.material)
}

/// Set of positions holding a closed opaque `PlacedFurniture` door or screen for FOV computation.
pub fn closed_opaque_furniture_cells(world: &World) -> std::collections::BTreeSet<GridPos> {
    let reg = world.resource::<ContentRegistry>();
    let mut set = std::collections::BTreeSet::new();
    for er in world.iter_entities() {
        if let (Some(p), Some(pf)) = (er.get::<GridPos>(), er.get::<PlacedFurniture>())
            && reg
                .furniture
                .get(&pf.def_id)
                .is_some_and(|d| d.blocks_sight_when_closed && (d.category != FurnitureCategory::Door || pf.closed))
        {
            set.insert(*p);
        }
    }
    set
}

pub fn floor_layout_for_province(
    biome: &crate::content::BiomeDef,
    seed: u64,
    floor: u8,
    total: u8,
    province: ClimateProvince,
) -> GeneratedMap {
    floor_layout_for_site(biome, seed, floor, total, province, 2)
}

pub fn floor_layout_for_site(
    biome: &crate::content::BiomeDef,
    seed: u64,
    floor: u8,
    total: u8,
    province: ClimateProvince,
    site_span: usize,
) -> GeneratedMap {
    let _ = floor_layout;
    let mut rng = SimRng::derive(seed, streams::MAPGEN + 100 * (floor as u64 + 1));
    let mut layout = if biome.id == "jade_imperial_capital" {
        crate::mapgen::imperial_capital_metropolis(&biome.map, &mut rng)
    } else {
        match biome.map.style {
            crate::content::MapStyle::RoomsAndCorridors if floor == 0 && site_span >= 3 && biome.id == "black_wind_stronghold" => {
                crate::mapgen::sect_peaks_for_tier(&biome.map, site_span, &mut rng)
            }
            crate::content::MapStyle::RoomsAndCorridors => crate::mapgen::rooms_and_corridors(&biome.map, &mut rng),
            crate::content::MapStyle::Village => crate::mapgen::settlement_for_province(&biome.map, province, crate::content::MapStyle::Village, &mut rng),
            crate::content::MapStyle::Market => crate::mapgen::settlement_for_province(&biome.map, province, crate::content::MapStyle::Market, &mut rng),
            crate::content::MapStyle::Sect if floor == 0 => {
                let arch = crate::mapgen::sect_archetype_for(&biome.id, province, seed);
                crate::mapgen::sect_layout_for_archetype(&biome.map, site_span, arch, &mut rng)
            }
            crate::content::MapStyle::Sect => crate::mapgen::sect_courtyard(&biome.map, &mut rng),
        }
    };
    let last = layout.rooms.len().saturating_sub(1);
    if floor + 1 < total && last > 0 {
        layout.map.set(layout.rooms[last].center(), Tile::StairsDown);
    }
    if floor > 0 {
        layout.map.set(layout.rooms[0].center(), Tile::StairsUp);
    }
    layout
}
