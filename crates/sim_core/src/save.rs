//! Save / load and replay.
//!
//! Two complementary mechanisms:
//! - **Snapshots** ([`SaveGame`]): the full simulation state as JSON. Entity references are
//!   stored as [`StableId`]s (never raw `Entity` bits) and both RNG streams are saved at their
//!   exact position, so a loaded game continues exactly as the original would have.
//! - **Replay** ([`ReplayLog`]): the world seed plus every submitted command. Because the
//!   simulation is deterministic, replaying the log rebuilds the same state. Used to verify
//!   saves and to reproduce bugs.

use crate::components::*;
use crate::content::ContentRegistry;
use crate::events::{LogEntry, MessageLog};
use crate::fov::TileSet;
use crate::grid::{Direction, GridPos, TileMap};
use crate::names::NameRng;
use crate::rng::{RngState, SimRng};
use crate::sim::{ActiveBiome, AdvanceOutcome, NextStableId, SimError, Simulation, WorldConfig, ZoneName};
use crate::systems::{GameTime, PlayerVision};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

/// Bumped whenever the save format changes incompatibly.
pub const SAVE_VERSION: u32 = 11;
/// Lowest save format version that can still be loaded & migrated forward cleanly.
pub const MIN_COMPATIBLE_SAVE_VERSION: u32 = 1;
/// Current game release version embedded in every newly written save file.
pub const GAME_VERSION_STR: &str = "v0.5.30";

/// An [`Action`] with stable ids in place of `Entity` handles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RecordedAction {
    Wait,
    Move { dir: Direction },
    Attack { target: u64 },
    AimedAttack { target: u64, aim: AimTarget },
    Probe { target: u64 },
    TravelTo { to: GridPos },
    PickUp { item: u64 },
    Drop { item: u64 },
    Equip { item: u64 },
    Unequip { item: u64 },
    Use { item: u64 },
    Throw { item: u64, to: GridPos },
    Meditate,
    Breakthrough,
    UseTechnique { slot: u8, to: GridPos },
    ChooseTechniqueEvolution { slot: u8, choice: u8 },
    Descend,
    Ascend,
    Explore,
    Talk { target: u64 },
    Give { item: u64, target: u64 },
    AskAbout { target: u64 },
    Insult { target: u64 },
    Recruit { target: u64 },
    Spar { target: u64 },
    Train { target: u64 },
    Threaten { target: u64 },
    Dismiss { target: u64 },
    ProposeBond { target: u64, bond: crate::social::Bond },
    Court { target: u64 },
    Confess { target: u64 },
    Marry { target: u64 },
    HaveChild { target: u64 },
    Seclude { years: u8 },
    ToggleHeirloom { item: u64 },
    SucceedAs { heir: u64 },
    Craft { recipe: u16 },
    RefineItem { item: u64 },
    InscribeItem { item: u64, enc: u16 },
    SocketItem { item: u64, gem: u64 },
    BloodBind { item: u64 },
    CommuneSpirit { item: u64 },
    HarvestCrop { crop: u64 },
    UseTeleportArray,
    WithdrawCurrency { kind: CurrencyKind },
    BuyItem { merchant: u64, item: u64 },
    SellItem { merchant: u64, item: u64 },
    SwearOath { target: u64, kind: crate::oaths::OathKind },
    ImpartDao { target: u64 },
    EmbraceDevotion { target: u64 },
    RebukeObsession { target: u64 },
    OfferIncense { tablet: u64 },
}

fn stable(world: &World, e: Entity) -> u64 {
    world.get::<StableId>(e).map_or(0, |id| id.0)
}

impl RecordedAction {
    pub fn from_action(world: &World, action: Action) -> Self {
        let s = |e| stable(world, e);
        match action {
            Action::Wait => Self::Wait,
            Action::Move(dir) => Self::Move { dir },
            Action::Attack(e) => Self::Attack { target: s(e) },
            Action::AimedAttack(e, aim) => Self::AimedAttack { target: s(e), aim },
            Action::Probe(e) => Self::Probe { target: s(e) },
            Action::TravelTo(to) => Self::TravelTo { to },
            Action::PickUp(e) => Self::PickUp { item: s(e) },
            Action::Drop(e) => Self::Drop { item: s(e) },
            Action::Equip(e) => Self::Equip { item: s(e) },
            Action::Unequip(e) => Self::Unequip { item: s(e) },
            Action::Use(e) => Self::Use { item: s(e) },
            Action::Throw(e, to) => Self::Throw { item: s(e), to },
            Action::Meditate => Self::Meditate,
            Action::Breakthrough => Self::Breakthrough,
            Action::UseTechnique(slot, to) => Self::UseTechnique { slot, to },
            Action::ChooseTechniqueEvolution(slot, choice) => Self::ChooseTechniqueEvolution { slot, choice },
            Action::Descend => Self::Descend,
            Action::Ascend => Self::Ascend,
            Action::Explore => Self::Explore,
            Action::Talk(t) => Self::Talk { target: s(t) },
            Action::Give(i, t) => Self::Give { item: s(i), target: s(t) },
            Action::AskAbout(t) => Self::AskAbout { target: s(t) },
            Action::Insult(t) => Self::Insult { target: s(t) },
            Action::Recruit(t) => Self::Recruit { target: s(t) },
            Action::Spar(t) => Self::Spar { target: s(t) },
            Action::Train(t) => Self::Train { target: s(t) },
            Action::Threaten(t) => Self::Threaten { target: s(t) },
            Action::Dismiss(t) => Self::Dismiss { target: s(t) },
            Action::ProposeBond(t, bond) => Self::ProposeBond { target: s(t), bond },
            Action::Court(t) => Self::Court { target: s(t) },
            Action::Confess(t) => Self::Confess { target: s(t) },
            Action::Marry(t) => Self::Marry { target: s(t) },
            Action::HaveChild(t) => Self::HaveChild { target: s(t) },
            Action::Seclude(years) => Self::Seclude { years },
            Action::ToggleHeirloom(i) => Self::ToggleHeirloom { item: s(i) },
            Action::SucceedAs(heir) => Self::SucceedAs { heir },
            Action::Craft(recipe) => Self::Craft { recipe },
            Action::RefineItem(i) => Self::RefineItem { item: s(i) },
            Action::InscribeItem(i, enc) => Self::InscribeItem { item: s(i), enc },
            Action::SocketItem(i, g) => Self::SocketItem { item: s(i), gem: s(g) },
            Action::BloodBind(i) => Self::BloodBind { item: s(i) },
            Action::CommuneSpirit(i) => Self::CommuneSpirit { item: s(i) },
            Action::HarvestCrop(c) => Self::HarvestCrop { crop: s(c) },
            Action::UseTeleportArray => Self::UseTeleportArray,
            Action::WithdrawCurrency(kind) => Self::WithdrawCurrency { kind },
            Action::BuyItem(m, i) => Self::BuyItem { merchant: s(m), item: s(i) },
            Action::SellItem(m, i) => Self::SellItem { merchant: s(m), item: s(i) },
            Action::SwearOath(t, kind) => Self::SwearOath { target: s(t), kind },
            Action::ImpartDao(t) => Self::ImpartDao { target: s(t) },
            Action::EmbraceDevotion(t) => Self::EmbraceDevotion { target: s(t) },
            Action::RebukeObsession(t) => Self::RebukeObsession { target: s(t) },
            Action::OfferIncense(t) => Self::OfferIncense { tablet: s(t) },
        }
    }

    /// Resolve stable ids back to entities (unknown ids become a placeholder that every action rejects).
    pub fn to_action(self, ids: &BTreeMap<u64, Entity>) -> Action {
        let e = |id: u64| ids.get(&id).copied().unwrap_or(Entity::PLACEHOLDER);
        match self {
            Self::Wait => Action::Wait,
            Self::Move { dir } => Action::Move(dir),
            Self::Attack { target } => Action::Attack(e(target)),
            Self::AimedAttack { target, aim } => Action::AimedAttack(e(target), aim),
            Self::Probe { target } => Action::Probe(e(target)),
            Self::TravelTo { to } => Action::TravelTo(to),
            Self::PickUp { item } => Action::PickUp(e(item)),
            Self::Drop { item } => Action::Drop(e(item)),
            Self::Equip { item } => Action::Equip(e(item)),
            Self::Unequip { item } => Action::Unequip(e(item)),
            Self::Use { item } => Action::Use(e(item)),
            Self::Throw { item, to } => Action::Throw(e(item), to),
            Self::Meditate => Action::Meditate,
            Self::Breakthrough => Action::Breakthrough,
            Self::UseTechnique { slot, to } => Action::UseTechnique(slot, to),
            Self::ChooseTechniqueEvolution { slot, choice } => Action::ChooseTechniqueEvolution(slot, choice),
            Self::Descend => Action::Descend,
            Self::Ascend => Action::Ascend,
            Self::Explore => Action::Explore,
            Self::Talk { target } => Action::Talk(e(target)),
            Self::Give { item, target } => Action::Give(e(item), e(target)),
            Self::AskAbout { target } => Action::AskAbout(e(target)),
            Self::Insult { target } => Action::Insult(e(target)),
            Self::Recruit { target } => Action::Recruit(e(target)),
            Self::Spar { target } => Action::Spar(e(target)),
            Self::Train { target } => Action::Train(e(target)),
            Self::Threaten { target } => Action::Threaten(e(target)),
            Self::Dismiss { target } => Action::Dismiss(e(target)),
            Self::ProposeBond { target, bond } => Action::ProposeBond(e(target), bond),
            Self::Court { target } => Action::Court(e(target)),
            Self::Confess { target } => Action::Confess(e(target)),
            Self::Marry { target } => Action::Marry(e(target)),
            Self::HaveChild { target } => Action::HaveChild(e(target)),
            Self::Seclude { years } => Action::Seclude(years),
            Self::ToggleHeirloom { item } => Action::ToggleHeirloom(e(item)),
            Self::SucceedAs { heir } => Action::SucceedAs(heir),
            Self::Craft { recipe } => Action::Craft(recipe),
            Self::RefineItem { item } => Action::RefineItem(e(item)),
            Self::InscribeItem { item, enc } => Action::InscribeItem(e(item), enc),
            Self::SocketItem { item, gem } => Action::SocketItem(e(item), e(gem)),
            Self::BloodBind { item } => Action::BloodBind(e(item)),
            Self::CommuneSpirit { item } => Action::CommuneSpirit(e(item)),
            Self::HarvestCrop { crop } => Action::HarvestCrop(e(crop)),
            Self::UseTeleportArray => Action::UseTeleportArray,
            Self::WithdrawCurrency { kind } => Action::WithdrawCurrency(kind),
            Self::BuyItem { merchant, item } => Action::BuyItem(e(merchant), e(item)),
            Self::SellItem { merchant, item } => Action::SellItem(e(merchant), e(item)),
            Self::SwearOath { target, kind } => Action::SwearOath(e(target), kind),
            Self::ImpartDao { target } => Action::ImpartDao(e(target)),
            Self::EmbraceDevotion { target } => Action::EmbraceDevotion(e(target)),
            Self::RebukeObsession { target } => Action::RebukeObsession(e(target)),
            Self::OfferIncense { tablet } => Action::OfferIncense(e(tablet)),
        }
    }
}

/// One entry of a [`ReplayLog`]: anything the human did that affects the simulation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplayCommand {
    /// A command submitted for the next player-controlled turn.
    Action(RecordedAction),
    /// The auto-collect settings were changed.
    SetAutoCollect(crate::content::AutoCollectRules),
    /// The player's romance preference was cycled.
    CycleRomancePref,
    /// Player continued lineage as an heir.
    SucceedAs(u64),
    /// Player travelled to another overworld site.
    TravelSite(u16),
    /// Player walked off a surface border into the neighboring overland cell.
    StepOverland { dx: i32, dy: i32 },
    /// Sect operations & colony commands.
    FoundSect,
    FoundSectMidrun { custom_name: Option<String> },
    EstablishSectOutpost { x: i32, y: i32 },
    ToggleSectControl,
    DesignateFacility { pos: GridPos, kind: Option<crate::sect::FacilityKind> },
    AssignDiscipleJob { id: u64, job: crate::sect::SectJob },
    RecruitOuterDisciple,
    TriggerSectWar,
    /// M8 Ascension & Immortal Realm commands.
    AscendImmortal,
    TravelWorld(String),
    TakeCelestialExam,
    ClaimOffice(String),
    PledgeCourtFaction(String),
    IssueEdict(u8),
    /// Interactive animated auto-explore / auto-travel / meditation stepping.
    StartAuto(RecordedAction),
    AutoSteps(u32),
    CancelAuto,
    /// Judgement passed on a beaten nemesis (by stable id).
    NemesisVerdict { target: u64, verdict: crate::nemesis::NemesisVerdict },
    /// Extract an organ from an adjacent corpse or captive.
    HarvestOrgan { target: u64, kind: OrganKind },
    /// Reanimate an adjacent corpse into a loyal corpse puppet.
    RefineCorpsePuppet { target: u64 },
    /// Graft a carried organ specimen onto the player from the Physician studio.
    GraftOrgan { item: u64 },
    /// Stronghold prison escape / parley action.
    PrisonAction(PrisonAction),
    /// Shackle an adjacent weakened enemy into captivity.
    ShackleCaptive { target: u64 },
    /// Manage an adjacent captive (ransom, interrogate, indoctrinate).
    CaptiveAction { target: u64, act: CaptiveAction },
    /// Sect merit donations & exchanges.
    SectDonateStones(u32),
    SectDonateItem(u64),
    SectMeritExchange(u8),
    /// Live multi-round Black-Market Auction actions.
    OpenAuction,
    AuctionBid { jump: bool },
    AuctionIntimidate,
    AuctionPass,
    AuctionConsign(u64),
    AuctionStalkWinner(u8),
    /// V2.6 Skills, Dao creation, Sealing Arrays, Ring Soul & Possession.
    LearnSkillFromNpc { npc: u64, skill: crate::skills::SkillRef },
    CreateCustomArt(crate::dao_creation::CustomArtSpec),
    ReviseCustomArt(String),
    TranscribeArtManual(String),
    AdoptCustomMethod(String),
    ForgetCustomArt(String),
    RenameCustomArt { id: String, name: String, callout: Option<String> },
    SwapCustomArtPayload { art_id: String, old_payload: crate::dao_creation::ArtPayload, new_payload: crate::dao_creation::ArtPayload },
    FuseCustomArts { art_a: String, art_b: String, name: Option<String> },
    EngraveSectStele(String),
    TeachCustomArt { art_id: String, target_sid: u64 },
    SealingArrayAction { array: u64, act: crate::sealing::SealingArrayAction },
    FormationAction { array: u64, act: crate::crafts::FormationAction },
    SocketItemByKind { item: u64, gem_kind: String },
    UnsocketGem { item: u64, slot_idx: u8 },
    EraseInscription { item: u64, slot_idx: u8 },
    AncientPrisonerAction { prisoner: u64, act: crate::sealing::AncientPrisonerAction },
    RingSoulAction { ring: u64, act: crate::possession::RingSoulAction },
    PossessBody { target: u64 },
    ReturnOriginalBody,
    SetMartialStance(crate::martial_arts::MartialStance),
    SnatchSentientPill { pill: u64 },
    LureSentientPill { pill: u64 },
    PonderStele { stele: u64 },
    /// V2.7 Live 80x50 Overworld, Freeform Dongfu & Mountain-Gate Honor Duels.
    EnterOverworld,
    EnterLocalTile,
    ToggleSwordFlight,
    DigWall(GridPos),
    ConstructDongfu { pos: GridPos, kind: BuildKind },
    BuyLandDeed,
    UpgradeDongfuVein,
    HarvestDongfuVein,
    AttuneDongfuResonance,
    PayLandTax(u64),
    StartGateChallenge,
    EnterTournament,
    VisitTeahouse,
    ImpostorAction { target: u64, act: crate::duels::ImpostorAction },
    /// V2.8 Playable Non-Human Species abilities.
    ToggleSpeciesForm,
    DevourMetal(u64),
    BondWielder(u64),
    DetachWielder,
    WhisperWielderDao,
    StitchCorpse(u64),
    StokeFurnace(u64),
    GhostPhase(Direction),
    /// V2.9 Corrupt Heavenly Court Bureaucracy & Censorate Audits.
    CourtCorruption(crate::immortal::CourtCorruptionAction),
    /// V3.1 PersonaStats rituals & visceral horror skill.
    SculptVisage,
    UnmaskHorrify,
    WashSpiritSpring,
    /// V3.2 Inter-province Teleport Array jump.
    TravelProvincialArray(u16),
    /// V3.4 Living Sect Membership, Peak Politics & 4-Stream Quests.
    EnrollSect {
        faction: String,
        rank: crate::sect::SectRank,
        peak: crate::sect_politics::SectPeak,
    },
    ContestPeakBudget(crate::sect_politics::SectPeak),
    CouncilVote {
        motion: crate::sect_politics::CouncilMotion,
        bribe_stones: u32,
    },
    SectPolitics(crate::sect_politics::SectPoliticsAction),
    QuestAction { quest_id: u32, claim: bool },
    QuestBoardAction { act: String, quest_id: u32, board_kind: String },
    /// Phase 2.5: Replay-safe World Atlas Informant / Divination intel reveals.
    AtlasIntelAction { act: String, rumor_id: u32 },
    /// V3.5 Mortal Emperor, Jade Imperial Palace Career & Longqi.
    ImperialAction(crate::mortal_empire::ImperialAction),
    /// V3.6 Body-Tempering (*Ti Xiu*), Pure Soul Sovereign & Playable Heart Demon (*Xinmo*).
    AscensionPath(crate::ascension_paths::AscensionPathAction),
    /// V3.7 Tianji Leaderboards, Dual-Identity Masks, Shadow Contracts & Grand Tournaments.
    TianjiAction(crate::tianji_scrolls::TianjiAction),
    /// V3.8 Dynamic Faction Territory Wars, Diplomacy, Caravans & Mountain-Gate Sieges.
    WarDiplomacy(crate::faction_wars::WarDiplomacyAction),
    /// V3.9 Emergent Alchemy, Natal Treasures (*Benming Fabao*), Gu Jars, Puppets & Banquets.
    NatalAlchemy(crate::natal_alchemy::NatalAlchemyAction),
    /// V3.10 Five-Phase Tile Chemistry, Acupoints (*Dianxue*), Leash Pills, Combos & Spirit-Ice.
    MartialMedicine(crate::martial_medicine::MartialMedicineAction),
    /// V3.11 Beast Ecology, Yao-King Beast Tides, Mounts, Herb Cross-Breeding, Heavenly Flames & Mijing.
    EcologyPhenomena(crate::ecology_phenomena::PhenomenaAction),
    /// V3.12 Four-Plane Immortal Overworlds, Celestial Politics, Peach Rebellion, Time Dilation & Diyu Reincarnation.
    CelestialDiyu(crate::diyu_celestial::CelestialDiyuAction),
    /// V4.2 Furniture, chest traps, trapdoors/basements, and harvestable resource nodes.
    FurnitureAct {
        target: u64,
        act: crate::furniture::FurnitureAction,
    },
    /// Unified spirit-herb crop inspection, watering, and spirit-stone infusion.
    CropAction {
        crop: u64,
        act: crate::crafts::CropAction,
    },
    /// Stabilize qi mishap, purge harmful deviation, or refine a mutation into a higher Dao trait.
    MutationAct {
        act: crate::cultivation::MutationAction,
        mutation_id: String,
    },
    StorytellerAct {
        target: u64,
        act: crate::teahouse::StorytellerAction,
    },
    DrinkingDuel {
        target: u64,
    },
    ToggleLightningGamble,
    RetemperGoldenCore,
    BiguanSeclude(u32),
    ToggleCultivationMode,
    AssembleManualSet(String),
    DeduceManualSet(String),
    HarvestNode(u64),
    SearchTrapdoors,
    ArchitectFloor { pos: GridPos, tile: crate::grid::Tile },
    ArchitectWall { pos: GridPos, is_window: bool },
    PlaceFurnitureKit { item_sid: u64, pos: GridPos },
    SetTutorialSafePractice(bool),
    ContinueTutorialToSandbox,
    TutorialUiMilestone(String),
    ToggleItemLock(u64),
    StoreItemInContainer {
        item: u64,
        container: Option<u64>,
    },
    MoveStackToContainer {
        item: u64,
        container: Option<u64>,
        whole_stack: bool,
    },
    DepositWorldStorage {
        chest: u64,
        item: u64,
        whole_stack: bool,
    },
    WithdrawWorldStorage {
        chest: u64,
        item: u64,
        whole_stack: bool,
        dest_container: Option<u64>,
    },
    DepositMatchingWorldStorage {
        chest: u64,
    },
    TakeAllWorldStorage {
        chest: u64,
        dest_container: Option<u64>,
    },
    TransferWorldStorageCoin {
        chest: u64,
        copper_delta: i64,
        low_stones_delta: i32,
    },
    AutoSortContainers,
    AppraiseItem(u64),
    FishAtWater(GridPos),
    MeditateChunk(u32),
    CultivateBodyChunk(u32),
    CultivateSoulChunk(u32),
    SectEntranceTrial {
        faction: String,
        peak: crate::sect_politics::SectPeak,
        sweeper_tribute: bool,
    },
    SectEntranceTrialStyled {
        faction: String,
        peak: crate::sect_politics::SectPeak,
        style: crate::sect_politics::SectTrialStyle,
    },
    SectTrialDialogAct {
        npc_sid: u64,
        act: String,
        arg: String,
    },
    SectTrialRivalFate {
        rival_sid: u64,
        ruthless: bool,
    },
    PlayGuqin,
    PickpocketNpc(u64),
    CaseNpcPockets(u64),
    PickpocketTarget {
        npc_sid: u64,
        item_sid: u64,
    },
    CrimeArrestChoice(crate::crime_justice::ArrestChoice),
    ServeBrigSentence,
    UsePrisonMasterKey,
    LaunderStolenItems {
        vendor_sid: u64,
        item_sids: Vec<u64>,
    },
    TakeSteleRubbing(u64),
    ForgeCounterfeitRelic(u64),
    AppraiseAnyItem(u64),
    RestylePlayerPortrait(crate::portrait::PortraitOverride),
    EquipIntoBodySlot {
        part_idx: u16,
        item_sid: u64,
    },
    UnequipBodySlot(u16),
    BegForAlms,
    EavesdropCrowd,
    StartPursuit(crate::poi_directory::TravelTarget),
    /// Phase 3: Playable *Diyu* Underworld Trial, Same-World Continuity & Companion Studio.
    EnterDiyuTrial { weapon_id: String },
    CompleteDiyuRevival,
    DeathDrinkMengPo,
    EmbarkSameWorldWanderer {
        spec: Box<crate::sim::CharacterSpec>,
        skip_years: u32,
        retire_living: bool,
    },
    CompanionManage {
        comp_sid: u64,
        act: String,
        arg_sid: u64,
    },
    /// Phase 6: Dynamic 2-Tier Earned Titles & Sticky Street Epithets.
    TitleEpithetAct(crate::titles_epithets::TitleEpithetAction),
    /// Phase 6: Nemesis Studio replay-safe actions.
    PinNemesisAtlas(u64),
    ContractNemesisShadow(u64),
    /// Phase 7 (`E7`): Mid-dialogue intrusive Heart-Demon whisper option.
    DialogueHeartDemonWhisper {
        npc_sid: u64,
        whisper_idx: u8,
    },
    /// Overhaul #1: Interactive Oath-Lawyer, Personal Disciple, Spirit Tablet & Obsession studio actions.
    SwearOathClause {
        target_sid: u64,
        kind: crate::oaths::OathKind,
        clause: crate::oaths::OathClause,
    },
    ImpartDaoDisciple {
        disciple_sid: u64,
    },
    EnshrineCarriedTablet,
    OfferIncenseTablet {
        tablet_sid: u64,
    },
    ResolveObsessionAction {
        target_sid: u64,
        embrace: bool,
    },
    /// Phase 7: All-Faction War-Table action targeting any major, regional minor, or custom sect slug.
    FactionWarBySlug {
        faction: String,
        act: String,
    },
    /// Phase 7.5: Reverend Insanity inspired Gu worm ecosystem actions.
    GuAct(crate::gu_worms::GuAction),
    /// Phase 7.5: Pin a timed Overworld wonder/phenomenon site.
    ChartTimedPhenomenon(String),
    /// Phase 8: Crucibles, anatomical Ti Xiu, Three Soul-Severings, grid-real Soul arts & Ascension Gate.
    Phase8Act(crate::crucible_soul_depth::Phase8CultivationAction),
    /// Phase 9A: Full-scale Immortal Continents, Mystical Clans, Court Ministries, Faith Shrines & Raids.
    HeavenCourtAct(crate::heaven_court_depth::HeavenCourtAction),
    /// Phase 12: Living Family, Companions & Lineage Drama.
    LivingBondResolve { event_id: u64, choice: u8 },
    AssignHeirPath { heir_sid: u64, path: crate::living_bonds::HeirPath },
    ClaimJadeLetter(u64),
    ResolveDuelPact(usize),
    PlaceDuelBet { bet_on_self: bool, wager: u64 },
    StartLiveDuelPact(usize),
    ConcedeHonorDuel,
    /// Phase 13: Sect Commander Mode & Direct Embody Any Disciple.
    EmbodySectMember(u64),
    SectCommanderAct { act: String, arg1: i64, arg2: String },
    /// Phase 4 (v0.5.30): En-Chou, Face (Mianzi) & Weijunzi Hypocrite Path.
    SettleWithGlance(u64),
    SpareBindLifeDebt(u64),
    CallInLifeDebt(u64),
    SilenceWitnessEvidence(u64),
    ExposeHypocriteScandal,
    SpawnBloodFeudAvenger(u64),
    /// Phase 5 (v0.5.30): Grand Wulin Dahui, Four Arts, Festivals & Legacy Caves.
    EnterWulinAssembly,
    ExitWulinAssembly,
    WulinBanquetAct(crate::wulin_assembly::WulinBanquetAction),
    WulinDaoDebate,
    WulinCloudDuel,
    WulinClaimFiveGreats(crate::wulin_assembly::FiveGreatsTitle),
    FestivalReleaseLantern,
    FestivalQingmingOffering,
    FestivalMidAutumnToast,
    FestivalGhostTrade(crate::festivals::GhostTradeOffer),
    PlayWeiqiMatch,
    PlayMoonlitGuqinDuet,
    CarveCliffPoem { title: String, verse: String },
    AdmireCliffPoem(u64),
    HiddenSweeperAct { sweeper_sid: u64, humble: bool },
    ImpartChuanGong(u64),
    CarveInheritanceCave(String),
    ClaimInheritanceCave(u64),
}

/// World seed + every command submitted since generation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReplayLog {
    pub config: WorldConfig,
    pub commands: Vec<ReplayCommand>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

fn is_healthy_part(c: &PartCondition) -> bool {
    *c == PartCondition::Healthy
}

/// Forgivingly deserialize an optional field so an unknown enum variant or changed field
/// from another game version falls back to `None` instead of breaking the whole save.
fn deserialize_forgiving_opt<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let opt = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(opt.and_then(|v| serde_json::from_value(v).ok()))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BodyPartSave {
    pub id: String,
    pub name: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equipped: Option<u64>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub internal: bool,
    #[serde(default, skip_serializing_if = "is_healthy_part")]
    pub condition: PartCondition,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InventorySave {
    pub items: Vec<u64>,
    pub capacity: f32,
}

/// Every saved component of one entity. Absent components are `None` / `false`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EntitySave {
    pub id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pos: Option<GridPos>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub proper_name: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub appearance: Option<Appearance>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creature: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub energy: Option<Energy>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health: Option<Health>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub combat: Option<Combat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faction: Option<Faction>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vision: Option<Vision>,
    #[serde(skip_serializing_if = "is_false")]
    pub has_viewshed: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub blocks: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub player: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub hostile_ai: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub dead: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub meditating: bool,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "deserialize_forgiving_opt")]
    pub intent: Option<RecordedAction>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub travel: Option<GridPos>,
    #[serde(skip_serializing_if = "is_false")]
    pub has_travel: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<Vec<BodyPartSave>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inventory: Option<InventorySave>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cultivation: Option<Cultivation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qi: Option<Qi>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub techniques: Option<Techniques>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mutations: Option<Mutations>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charges: Option<Charges>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<ItemInstance>,
    /// Active auto-explore session.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explore: Option<crate::explore::AutoExplore>,
    /// This creature is the secret realm's guardian.
    #[serde(skip_serializing_if = "is_false")]
    pub realm_guardian: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub persona: Option<Persona>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub portrait: Option<Portrait>,
    #[serde(skip_serializing_if = "is_false")]
    pub neutral_ai: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub home: Option<Home>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub traits: Option<PersonalityTraits>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona_stats: Option<crate::persona_stats::PersonaStats>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destiny_fate: Option<crate::destiny::DestinyFate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spirit_root: Option<SpiritRoot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub companion: Option<Companion>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_mercenary: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub romance_pref: Option<RomancePref>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub physiques: Option<InnatePhysiques>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub three_paths: Option<ThreePaths>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dao_mastery: Option<DaoMastery>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pill_toxicity: Option<PillToxicity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placed_formation: Option<PlacedFormation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aura_stance: Option<AuraStance>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spirit_tablet: Option<SpiritTablet>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spirit_crop: Option<SpiritCrop>,
    #[serde(skip_serializing_if = "is_false")]
    pub commander_cursor: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colonist_ai: Option<crate::sect::ColonistAi>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wallet: Option<Wallet>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skills: Option<crate::skills::LearnedSkills>,
    /// Board id when this creature is a nemesis.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nemesis: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corpse: Option<Corpse>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grafted_organs: Option<GraftedOrgans>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corpse_puppet: Option<CorpsePuppet>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meridian_seal: Option<MeridianSeal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prison_door: Option<PrisonDoor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prison_warden: Option<PrisonWarden>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caged_captive: Option<CagedCaptive>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elemental_damage: Option<ElementalDamageTaken>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ancient_prisoner: Option<AncientPrisoner>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sentient_pill: Option<SentientPill>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qi_mishap: Option<QiMishap>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overworld_roving: Option<OverworldRovingRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placed_structure: Option<PlacedStructure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tax_collector: Option<LandTaxCollector>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub honor_duelist: Option<HonorDuelist>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub impostor: Option<ImpostorState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub non_human: Option<crate::species::NonHumanState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden_non_human: Option<crate::non_human_world::HiddenNonHuman>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swim_state: Option<SwimState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bathhouse_buff: Option<BathhouseBuff>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placed_furniture: Option<PlacedFurniture>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harvest_node: Option<HarvestableNode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feng_shui_exposure: Option<FengShuiExposure>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub npc_schedule: Option<NpcSchedule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pursuit: Option<crate::poi_directory::ActivePursuit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallen_wallet: Option<crate::continuity::FallenRemainsWallet>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub companion_order: Option<crate::companions::CompanionOrder>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub construct_puppet: Option<ConstructPuppet>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tamed_beast: Option<TamedBeast>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combat_status: Option<CombatStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rival_expedition: Option<RivalExpeditionMember>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earned_titles: Option<crate::titles_epithets::EarnedTitles>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_avatar: Option<crate::natal_alchemy::ArtifactSpiritAvatar>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multi_footprint: Option<MultiTileFootprint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wildlife_ai: Option<WildlifeAi>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_monster: Option<DisguisedOldMonster>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auction_guest: Option<AuctionGuest>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tactical: Option<TacticalState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature_companion: Option<crate::main_saga::SignatureCompanionId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_vessel: Option<OriginalVessel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub martial_choreography: Option<crate::martial_arts::MartialChoreography>,
}

/// Summary metadata extracted quickly from a [`SaveGame`] without spawning the full ECS world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveSummary {
    pub character_name: String,
    pub realm: String,
    pub zone_name: String,
    pub ticks: u64,
    pub day: u64,
    pub seed: u64,
    pub game_version: String,
    pub format_version: u32,
    pub is_legacy: bool,
    pub slot_label: String,
    pub locked: bool,
    pub saved_unix_sec: u64,
    pub sect_mode: bool,
}

fn title_case_slug(slug: &str) -> String {
    slug.split('_')
        .filter(|s| !s.is_empty())
        .map(|w| {
            let mut ch = w.chars();
            match ch.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), ch.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A complete snapshot of a simulation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveGame {
    pub version: u32,
    /// Human-readable release version that wrote this save (e.g. `"v0.5.11"`).
    #[serde(default)]
    pub game_version: String,
    /// Optional user-assigned label for multi-slot Save Manager entries.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub slot_label: String,
    /// Protected copy lock flag: locked slots refuse overwrite/delete until explicitly unlocked.
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    /// Unix timestamp (seconds) stamped by the frontend when saving to disk.
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub saved_unix_sec: u64,
    /// Mods loaded when the game was saved (informational).
    #[serde(default)]
    pub mods: Vec<String>,
    pub seed: u64,
    #[serde(default)]
    pub biome: String,
    #[serde(default)]
    pub zone_name: String,
    #[serde(default)]
    pub ticks: u64,
    pub map: Vec<String>,
    /// Explored cells, one string of `0`/`1` per map row.
    #[serde(default)]
    pub explored: Vec<String>,
    #[serde(default)]
    pub log: Vec<LogEntry>,
    #[serde(default)]
    pub log_total: u64,
    #[serde(default)]
    pub next_stable_id: u64,
    pub rng: RngState,
    pub name_rng: RngState,
    pub entities: Vec<EntitySave>,
    #[serde(default, deserialize_with = "deserialize_forgiving_opt")]
    pub replay: Option<ReplayLog>,
    /// Floors of the secret realm, including snapshots of floors not currently active.
    #[serde(default)]
    pub dungeon: crate::dungeon::Dungeon,
    #[serde(default)]
    pub stats: crate::dungeon::RunStats,
    /// The player's auto-collect settings.
    #[serde(default)]
    pub auto_collect: Option<crate::content::AutoCollectRules>,
    /// Who thinks what of whom.
    #[serde(default)]
    pub social: crate::social::SocialGraph,
    /// Player faction reputation.
    #[serde(default)]
    pub reputation: crate::social::Reputation,
    /// Clan, heirlooms & ancestors across generations.
    #[serde(default)]
    pub clan: crate::family::ClanState,
    #[serde(default)]
    pub surfaces: crate::surfaces::SurfaceMap,
    #[serde(default)]
    pub tribulation: crate::cultivation::TribulationState,
    #[serde(default)]
    pub pending_telegraphs: crate::tactical_realms::PendingTelegraphs,
    #[serde(default)]
    pub living_bonds: crate::living_bonds::LivingBondsState,
    #[serde(default)]
    pub sect_commander: crate::sect_commander::SectCommanderState,
    /// Overworld sites, factions, off-screen NPCs, chronicles & legends.
    #[serde(default)]
    pub world_state: crate::world_sim::WorldState,
    /// Sect state & shared job board facilities.
    #[serde(default)]
    pub sect: crate::sect::SectState,
    #[serde(default)]
    pub job_board: crate::sect::SettlementJobBoard,
    /// Multi-world & Heavenly Court state.
    #[serde(default)]
    pub immortal: crate::immortal::ImmortalState,
    /// Player knowledge bits unlocked per NPC [`StableId`].
    #[serde(default)]
    pub knowledge: crate::knowledge::NpcKnowledge,
    /// Binding Heart-Demon Oaths across parties.
    #[serde(default)]
    pub oaths: crate::oaths::OathLedger,
    /// Hidden Yandere Obsession & Concealment tracks.
    #[serde(default)]
    pub obsession: crate::oaths::ObsessionLedger,
    /// Faction Hierarchy Board of nemeses.
    #[serde(default)]
    pub nemesis: crate::nemesis::NemesisBoard,
    /// Restocking merchant state, sect merit balance, live auction & post-auction ambushes.
    #[serde(default)]
    pub commerce: crate::commerce::CommerceState,
    /// Procedural NPC skills & fortuitous encounter triggers.
    #[serde(default)]
    pub skill_registry: crate::skills::SkillRegistry,
    /// Player-created martial arts & cultivation scriptures.
    #[serde(default)]
    pub custom_arts: crate::dao_creation::CustomArtsRegistry,
    #[serde(default)]
    pub tutorial: crate::tutorial::TutorialState,
    #[serde(default)]
    pub sect_politics: crate::sect_politics::SectPoliticsState,
    #[serde(default)]
    pub quest_log: crate::quests::QuestLog,
    #[serde(default)]
    pub mortal_empire: crate::mortal_empire::MortalEmpireState,
    #[serde(default)]
    pub ascension_paths: crate::ascension_paths::AscensionPathsState,
    #[serde(default)]
    pub tianji: crate::tianji_scrolls::TianjiState,
    #[serde(default)]
    pub diplomacy: crate::faction_wars::FactionDiplomacyState,
    #[serde(default)]
    pub natal_alchemy: crate::natal_alchemy::NatalAlchemyState,
    #[serde(default)]
    pub martial_medicine: crate::martial_medicine::MartialMedicineState,
    #[serde(default)]
    pub ecology: crate::ecology_phenomena::EcologyPhenomenaState,
    #[serde(default)]
    pub celestial_diyu: crate::diyu_celestial::CelestialDiyuState,
    #[serde(default)]
    pub poi_directory: crate::poi_directory::PoiDirectoryState,
    #[serde(default)]
    pub biaoju: crate::biaoju_caravan::BiaojuState,
    #[serde(default)]
    pub atlas_intel: crate::atlas_intel::AtlasIntelState,
    #[serde(default)]
    pub diyu_continuity: crate::continuity::DiyuContinuityState,
    #[serde(default)]
    pub crime_justice: crate::crime_justice::CrimeJusticeState,
    #[serde(default)]
    pub heaven_depth: crate::heaven_court_depth::HeavenCourtDepthState,
    #[serde(default)]
    pub homestead: crate::furniture::HomesteadState,
    #[serde(default)]
    pub teahouse: crate::teahouse::TeahouseState,
    #[serde(default)]
    pub cultivation_rituals: crate::cultivation::crucible::CultivationRitualState,
    #[serde(default)]
    pub manual_fragments: crate::manuals::ManualFragmentState,
    #[serde(default)]
    pub jianghu_code: crate::jianghu_code::JianghuCodeState,
    #[serde(default)]
    pub wulin_assembly: crate::wulin_assembly::WulinAssemblyState,
    #[serde(default)]
    pub festivals: crate::festivals::FestivalState,
    #[serde(default)]
    pub legacy_arts: crate::legacy_arts::LegacyArtsState,
    #[serde(default)]
    pub chaos: crate::chaos::ChaosState,
    #[serde(default)]
    pub world_depth: crate::world_depth::WorldDepthState,
    #[serde(default)]
    pub menagerie: crate::companions::MenagerieState,
    #[serde(default)]
    pub wacky_mini: crate::wacky_mini::WackyMiniState,
    #[serde(default)]
    pub proc_events: crate::proc_events::ProcEventState,
    #[serde(default)]
    pub lore_codex: crate::lore_codex::LoreCodexState,
    #[serde(default)]
    pub main_saga: crate::main_saga::MainSagaState,
    #[serde(default)]
    pub possession: crate::possession::PossessionState,
}

#[derive(Debug)]
pub enum SaveError {
    Io(String),
    Format(String),
    Version { found: u32, expected: u32 },
    Sim(SimError),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::Io(e) => write!(f, "save file error: {e}"),
            SaveError::Format(e) => write!(f, "save file is corrupt: {e}"),
            SaveError::Version { found, expected } => {
                write!(f, "save file version {found} is not supported (expected {expected})")
            }
            SaveError::Sim(e) => write!(f, "cannot rebuild the saved world: {e}"),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<SimError> for SaveError {
    fn from(e: SimError) -> Self {
        SaveError::Sim(e)
    }
}

impl SaveGame {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("save data is always serializable")
    }

    pub fn from_json(text: &str) -> Result<Self, SaveError> {
        let save: SaveGame = serde_json::from_str(text).map_err(|e| SaveError::Format(e.to_string()))?;
        if save.version < MIN_COMPATIBLE_SAVE_VERSION || save.version > SAVE_VERSION {
            return Err(SaveError::Version { found: save.version, expected: SAVE_VERSION });
        }
        Ok(save)
    }

    /// Game release version string, falling back cleanly for legacy pre-v0.5.11 saves.
    pub fn effective_game_version(&self) -> String {
        if !self.game_version.trim().is_empty() {
            self.game_version.trim().to_string()
        } else {
            format!("<=v0.5.10 (fmt v{})", self.version)
        }
    }

    /// True if written by an older game build or older snapshot format revision.
    pub fn is_legacy_version(&self) -> bool {
        self.game_version.trim() != GAME_VERSION_STR || self.version < SAVE_VERSION
    }

    /// Extract human-readable slot summary metadata.
    pub fn summary(&self) -> SaveSummary {
        self.summary_with_content(None)
    }

    /// Extract human-readable slot summary metadata, resolving realm names via loaded content when present.
    pub fn summary_with_content(&self, content: Option<&ContentRegistry>) -> SaveSummary {
        let leader = self
            .entities
            .iter()
            .find(|e| e.player)
            .or_else(|| self.entities.iter().find(|e| e.commander_cursor));
        let sect_mode = leader.is_some_and(|e| e.commander_cursor && !e.player);
        let character_name = leader
            .and_then(|e| e.name.as_deref())
            .filter(|n| !n.trim().is_empty())
            .unwrap_or("Wanderer")
            .to_string();
        let realm = if let Some(c) = leader.and_then(|e| e.cultivation.as_ref()) {
            if let Some(def) = content.and_then(|reg| reg.realms.get(&c.realm)) {
                if let Some(st) = def.stages.get(c.stage as usize).filter(|s| !s.trim().is_empty()) {
                    format!("{} ({})", def.name, st)
                } else {
                    def.name.clone()
                }
            } else {
                let pretty = title_case_slug(&c.realm);
                if pretty.is_empty() { "Mortal".to_string() } else { pretty }
            }
        } else if sect_mode {
            "Sect Commander".to_string()
        } else {
            "Mortal".to_string()
        };
        let day = self.ticks / crate::systems::TICKS_PER_DAY + 1;
        let zone_name = if self.zone_name.trim().is_empty() {
            title_case_slug(&self.biome)
        } else {
            self.zone_name.clone()
        };
        SaveSummary {
            character_name,
            realm,
            zone_name,
            ticks: self.ticks,
            day,
            seed: self.seed,
            game_version: self.effective_game_version(),
            format_version: self.version,
            is_legacy: self.is_legacy_version(),
            slot_label: self.slot_label.clone(),
            locked: self.locked,
            saved_unix_sec: self.saved_unix_sec,
            sect_mode,
        }
    }

    pub fn write_to(&self, path: &Path) -> Result<(), SaveError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| SaveError::Io(e.to_string()))?;
        }
        let bytes = serde_json::to_vec(self).map_err(|e| SaveError::Io(e.to_string()))?;
        std::fs::write(path, bytes).map_err(|e| SaveError::Io(e.to_string()))
    }

    pub fn read_from(path: &Path) -> Result<Self, SaveError> {
        let text = std::fs::read_to_string(path).map_err(|e| SaveError::Io(e.to_string()))?;
        Self::from_json(&text)
    }
}

impl Simulation {
    /// Snapshot the whole simulation.
    pub fn save(&mut self) -> SaveGame {
        let replay = self.replay.clone();
        let world = self.world_mut();
        let mut ids: Vec<(u64, Entity)> =
            world.query::<(Entity, &StableId)>().iter(world).map(|(e, id)| (id.0, e)).collect();
        ids.sort();
        let entities = ids.into_iter().map(|(id, e)| save_entity(world, id, e)).collect();

        let map = world.resource::<TileMap>().clone();
        let explored_set = &world.resource::<PlayerVision>().explored;
        let explored = (0..map.height())
            .map(|y| (0..map.width()).map(|x| if explored_set.contains(GridPos::new(x, y)) { '1' } else { '0' }).collect())
            .collect();
        let log = world.resource::<MessageLog>();
        SaveGame {
            version: SAVE_VERSION,
            game_version: GAME_VERSION_STR.to_string(),
            slot_label: String::new(),
            locked: false,
            saved_unix_sec: 0,
            mods: world.resource::<ContentRegistry>().loaded_mods.clone(),
            seed: world.resource::<crate::rng::WorldSeed>().0,
            biome: world.resource::<ActiveBiome>().0.clone(),
            zone_name: world.resource::<ZoneName>().0.clone(),
            ticks: world.resource::<GameTime>().ticks,
            map: map.to_ascii(),
            explored,
            log: log.entries().cloned().collect(),
            log_total: log.total(),
            next_stable_id: world.resource::<NextStableId>().0,
            rng: world.resource::<SimRng>().state(),
            name_rng: world.resource::<NameRng>().0.state(),
            entities,
            replay,
            dungeon: world.resource::<crate::dungeon::Dungeon>().clone(),
            stats: *world.resource::<crate::dungeon::RunStats>(),
            auto_collect: Some(world.resource::<crate::content::AutoCollectRules>().clone()),
            social: world.resource::<crate::social::SocialGraph>().clone(),
            reputation: world.resource::<crate::social::Reputation>().clone(),
            clan: world.resource::<crate::family::ClanState>().clone(),
            surfaces: world.resource::<crate::surfaces::SurfaceMap>().clone(),
            tribulation: world.resource::<crate::cultivation::TribulationState>().clone(),
            pending_telegraphs: world.resource::<crate::tactical_realms::PendingTelegraphs>().clone(),
            living_bonds: world.resource::<crate::living_bonds::LivingBondsState>().clone(),
            sect_commander: world.resource::<crate::sect_commander::SectCommanderState>().clone(),
            world_state: world.resource::<crate::world_sim::WorldState>().clone(),
            sect: world.resource::<crate::sect::SectState>().clone(),
            job_board: world.resource::<crate::sect::SettlementJobBoard>().clone(),
            immortal: world.resource::<crate::immortal::ImmortalState>().clone(),
            knowledge: world.resource::<crate::knowledge::NpcKnowledge>().clone(),
            oaths: world.resource::<crate::oaths::OathLedger>().clone(),
            obsession: world.resource::<crate::oaths::ObsessionLedger>().clone(),
            nemesis: world.resource::<crate::nemesis::NemesisBoard>().clone(),
            commerce: world.resource::<crate::commerce::CommerceState>().clone(),
            skill_registry: world
                .get_resource::<crate::skills::SkillRegistry>()
                .cloned()
                .unwrap_or_default(),
            custom_arts: world
                .get_resource::<crate::dao_creation::CustomArtsRegistry>()
                .cloned()
                .unwrap_or_default(),
            tutorial: world
                .get_resource::<crate::tutorial::TutorialState>()
                .cloned()
                .unwrap_or_default(),
            sect_politics: world
                .get_resource::<crate::sect_politics::SectPoliticsState>()
                .cloned()
                .unwrap_or_default(),
            quest_log: world
                .get_resource::<crate::quests::QuestLog>()
                .cloned()
                .unwrap_or_default(),
            mortal_empire: world
                .get_resource::<crate::mortal_empire::MortalEmpireState>()
                .cloned()
                .unwrap_or_default(),
            ascension_paths: world
                .get_resource::<crate::ascension_paths::AscensionPathsState>()
                .cloned()
                .unwrap_or_default(),
            tianji: world
                .get_resource::<crate::tianji_scrolls::TianjiState>()
                .cloned()
                .unwrap_or_default(),
            diplomacy: world
                .get_resource::<crate::faction_wars::FactionDiplomacyState>()
                .cloned()
                .unwrap_or_default(),
            natal_alchemy: world
                .get_resource::<crate::natal_alchemy::NatalAlchemyState>()
                .cloned()
                .unwrap_or_default(),
            martial_medicine: world
                .get_resource::<crate::martial_medicine::MartialMedicineState>()
                .cloned()
                .unwrap_or_default(),
            ecology: world
                .get_resource::<crate::ecology_phenomena::EcologyPhenomenaState>()
                .cloned()
                .unwrap_or_default(),
            celestial_diyu: world
                .get_resource::<crate::diyu_celestial::CelestialDiyuState>()
                .cloned()
                .unwrap_or_default(),
            poi_directory: world
                .get_resource::<crate::poi_directory::PoiDirectoryState>()
                .cloned()
                .unwrap_or_default(),
            biaoju: world
                .get_resource::<crate::biaoju_caravan::BiaojuState>()
                .cloned()
                .unwrap_or_default(),
            atlas_intel: world
                .get_resource::<crate::atlas_intel::AtlasIntelState>()
                .cloned()
                .unwrap_or_default(),
            diyu_continuity: world
                .get_resource::<crate::continuity::DiyuContinuityState>()
                .cloned()
                .unwrap_or_default(),
            crime_justice: world
                .get_resource::<crate::crime_justice::CrimeJusticeState>()
                .cloned()
                .unwrap_or_default(),
            heaven_depth: world
                .get_resource::<crate::heaven_court_depth::HeavenCourtDepthState>()
                .cloned()
                .unwrap_or_default(),
            homestead: world
                .get_resource::<crate::furniture::HomesteadState>()
                .cloned()
                .unwrap_or_default(),
            teahouse: world
                .get_resource::<crate::teahouse::TeahouseState>()
                .cloned()
                .unwrap_or_default(),
            cultivation_rituals: world
                .get_resource::<crate::cultivation::crucible::CultivationRitualState>()
                .cloned()
                .unwrap_or_default(),
            manual_fragments: world
                .get_resource::<crate::manuals::ManualFragmentState>()
                .cloned()
                .unwrap_or_default(),
            jianghu_code: world
                .get_resource::<crate::jianghu_code::JianghuCodeState>()
                .cloned()
                .unwrap_or_default(),
            wulin_assembly: world
                .get_resource::<crate::wulin_assembly::WulinAssemblyState>()
                .cloned()
                .unwrap_or_default(),
            festivals: world
                .get_resource::<crate::festivals::FestivalState>()
                .cloned()
                .unwrap_or_default(),
            legacy_arts: world
                .get_resource::<crate::legacy_arts::LegacyArtsState>()
                .cloned()
                .unwrap_or_default(),
            chaos: world
                .get_resource::<crate::chaos::ChaosState>()
                .cloned()
                .unwrap_or_default(),
            world_depth: world
                .get_resource::<crate::world_depth::WorldDepthState>()
                .cloned()
                .unwrap_or_default(),
            menagerie: world
                .get_resource::<crate::companions::MenagerieState>()
                .cloned()
                .unwrap_or_default(),
            wacky_mini: world
                .get_resource::<crate::wacky_mini::WackyMiniState>()
                .cloned()
                .unwrap_or_default(),
            proc_events: world
                .get_resource::<crate::proc_events::ProcEventState>()
                .cloned()
                .unwrap_or_default(),
            lore_codex: world
                .get_resource::<crate::lore_codex::LoreCodexState>()
                .cloned()
                .unwrap_or_default(),
            main_saga: world
                .get_resource::<crate::main_saga::MainSagaState>()
                .cloned()
                .unwrap_or_default(),
            possession: world
                .get_resource::<crate::possession::PossessionState>()
                .cloned()
                .unwrap_or_default(),
        }
    }

    /// Rebuild a simulation from a snapshot, migrating compatible older versions cleanly.
    pub fn load(content: ContentRegistry, save: &SaveGame) -> Result<Simulation, SaveError> {
        if save.version < MIN_COMPATIBLE_SAVE_VERSION || save.version > SAVE_VERSION {
            return Err(SaveError::Version { found: save.version, expected: SAVE_VERSION });
        }
        let mut migration_fixups = 0usize;
        let biome_id: String = if content.biomes.contains_key(&save.biome) {
            save.biome.clone()
        } else {
            migration_fixups += 1;
            if content.biomes.contains_key("river_village") {
                "river_village".to_string()
            } else if content.biomes.contains_key("azure_cloud_sect") {
                "azure_cloud_sect".to_string()
            } else {
                content
                    .biomes
                    .keys()
                    .next()
                    .cloned()
                    .ok_or_else(|| SimError::UnknownBiome(save.biome.clone()))?
            }
        };
        let fallback_rows = [
            "########",
            "#......#",
            "#......#",
            "########",
        ];
        let map = if save.map.is_empty() {
            migration_fixups += 1;
            TileMap::from_ascii(&fallback_rows)
        } else {
            let rows: Vec<&str> = save.map.iter().map(String::as_str).collect();
            TileMap::from_ascii(&rows)
        };
        let (map_w, map_h) = (map.width().max(1), map.height().max(1));
        let sanitized_entities = sanitize_entities_for_load(
            &content,
            &save.custom_arts,
            &save.entities,
            map_w,
            map_h,
            &mut migration_fixups,
        );

        let mut sim = Simulation::with_map(content, save.seed, &biome_id, map)?;
        sim.replay = save.replay.clone();
        let world = sim.world_mut();
        spawn_entities(world, &sanitized_entities);

        // Resources.
        world.resource_mut::<GameTime>().ticks = save.ticks;
        world.insert_resource(save.dungeon.clone());
        world.insert_resource(save.stats);
        world.insert_resource(save.social.clone());
        world.insert_resource(save.reputation.clone());
        world.insert_resource(save.clan.clone());
        world.insert_resource(save.surfaces.clone());
        world.insert_resource(save.tribulation.clone());
        world.insert_resource(save.pending_telegraphs.clone());
        world.insert_resource(save.living_bonds.clone());
        world.insert_resource(save.sect_commander.clone());
        world.insert_resource(save.world_state.clone());
        world.insert_resource(save.sect.clone());
        world.insert_resource(save.job_board.clone());
        world.insert_resource(save.immortal.clone());
        world.insert_resource(save.knowledge.clone());
        world.insert_resource(save.oaths.clone());
        world.insert_resource(save.obsession.clone());
        world.insert_resource(save.nemesis.clone());
        world.insert_resource(save.commerce.clone());
        world.insert_resource(save.skill_registry.clone());
        world.insert_resource(save.custom_arts.clone());
        world.insert_resource(save.tutorial.clone());
        world.insert_resource(save.sect_politics.clone());
        world.insert_resource(save.quest_log.clone());
        world.insert_resource(save.mortal_empire.clone());
        world.insert_resource(save.ascension_paths.clone());
        world.insert_resource(save.tianji.clone());
        world.insert_resource(save.diplomacy.clone());
        world.insert_resource(save.natal_alchemy.clone());
        world.insert_resource(save.martial_medicine.clone());
        world.insert_resource(save.ecology.clone());
        world.insert_resource(save.celestial_diyu.clone());
        if let Some(rules) = &save.auto_collect {
            world.insert_resource(rules.clone());
        }
        world.insert_resource(ZoneName(save.zone_name.clone()));
        world.insert_resource(SimRng::from_state(save.rng));
        world.insert_resource(NameRng(SimRng::from_state(save.name_rng)));
        world.resource_mut::<NextStableId>().0 = save.next_stable_id.max(
            sanitized_entities.iter().map(|e| e.id).max().unwrap_or(0),
        );
        world.resource_mut::<MessageLog>().restore(save.log.clone(), save.log_total);
        if save.version < SAVE_VERSION
            || (!save.game_version.trim().is_empty() && save.game_version.trim() != GAME_VERSION_STR)
            || migration_fixups > 0
        {
            let from_ver = save.effective_game_version();
            let note = if migration_fixups > 0 {
                format!("Migrated save from {from_ver} to {GAME_VERSION_STR} ({migration_fixups} missing/legacy content entry skipped).")
            } else {
                format!("Loaded save from {from_ver} into {GAME_VERSION_STR}.")
            };
            world.resource_mut::<MessageLog>().push(save.ticks, note);
        }
        let mut explored = TileSet::for_map(world.resource::<TileMap>());
        for (y, row) in save.explored.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                if c == '1' {
                    explored.insert(GridPos::new(x as i32, y as i32));
                }
            }
        }
        world.resource_mut::<PlayerVision>().explored = explored;
        sim.refresh_vision();
        // Restore the exact saved POI directory after refresh_vision so load() is strictly
        // state_hash-idempotent even when a save was taken right after an un-refreshed spawn.
        sim.world_mut().insert_resource(save.poi_directory.clone());
        sim.world_mut().insert_resource(save.biaoju.clone());
        sim.world_mut().insert_resource(save.atlas_intel.clone());
        sim.world_mut().insert_resource(save.diyu_continuity.clone());
        sim.world_mut().insert_resource(save.crime_justice.clone());
        sim.world_mut().insert_resource(save.heaven_depth.clone());
        sim.world_mut().insert_resource(save.homestead.clone());
        sim.world_mut().insert_resource(save.teahouse.clone());
        sim.world_mut().insert_resource(save.cultivation_rituals.clone());
        sim.world_mut().insert_resource(save.manual_fragments.clone());
        sim.world_mut().insert_resource(save.jianghu_code.clone());
        sim.world_mut().insert_resource(save.wulin_assembly.clone());
        sim.world_mut().insert_resource(save.festivals.clone());
        sim.world_mut().insert_resource(save.legacy_arts.clone());
        sim.world_mut().insert_resource(save.chaos.clone());
        sim.world_mut().insert_resource(save.world_depth.clone());
        sim.world_mut().insert_resource(save.menagerie.clone());
        sim.world_mut().insert_resource(save.wacky_mini.clone());
        sim.world_mut().insert_resource(save.proc_events.clone());
        sim.world_mut().insert_resource(save.lore_codex.clone());
        sim.world_mut().insert_resource(save.main_saga.clone());
        sim.world_mut().insert_resource(save.possession.clone());
        let is_tut = save
            .replay
            .as_ref()
            .and_then(|r| r.config.character.as_ref())
            .and_then(|c| c.tutorial_chapter)
            .is_some();
        if !is_tut && !save.diyu_continuity.in_diyu_trial && save.immortal.current_world == "mortal_jianghu" {
            let reg_snap = sim.content().clone();
            let seed_snap = sim.seed();
            let ow_refresh = {
                let mut ws = sim.world_mut().resource_mut::<crate::world_sim::WorldState>();
                let changed = crate::regional_factions::ensure_regional_minor_factions_backfilled(
                    &mut ws,
                    seed_snap,
                    &reg_snap,
                );
                if changed && ws.in_overworld_map {
                    Some((ws.sword_flight, ws.grid.clone(), ws.sites.clone()))
                } else {
                    None
                }
            };
            if let Some((flight, grid, sites)) = ow_refresh {
                let has_skiff = sim.player_has_skiff();
                *sim.world_mut().resource_mut::<TileMap>() =
                    grid.to_tile_map_passable(&sites, flight, has_skiff);
            }
        }
        Ok(sim)
    }

    /// Rebuild a world by replaying its seed and commands.
    pub fn replay(content: ContentRegistry, log: &ReplayLog) -> Result<Simulation, SimError> {
        let mut sim = Simulation::new(content, log.config.clone())?;
        sim.advance_until_input();
        for command in &log.commands {
            match command {
                ReplayCommand::Action(action) => {
                    let ids = sim.stable_id_map();
                    sim.submit(action.to_action(&ids));
                    sim.advance_until_input();
                }
                ReplayCommand::SetAutoCollect(rules) => sim.set_auto_collect_rules(rules.clone()),
                ReplayCommand::CycleRomancePref => {
                    sim.cycle_romance_pref();
                }
                ReplayCommand::SucceedAs(heir) => {
                    let _ = sim.succeed_as(*heir);
                }
                ReplayCommand::TravelSite(site) => {
                    let _ = sim.travel_to_site(*site);
                }
                ReplayCommand::StepOverland { dx, dy } => {
                    let departure = sim.player_pos();
                    let _ = sim.step_overland(*dx, *dy, departure, false);
                }
                ReplayCommand::FoundSect => {
                    let _ = sim.found_sect_inner(None, false);
                }
                ReplayCommand::FoundSectMidrun { custom_name } => {
                    let _ = sim.found_sect_midrun_inner(custom_name.clone(), false);
                }
                ReplayCommand::EstablishSectOutpost { x, y } => {
                    let _ = sim.establish_sect_outpost_inner(*x, *y, false);
                }
                ReplayCommand::ToggleSectControl => {
                    let _ = sim.toggle_sect_control();
                }
                ReplayCommand::DesignateFacility { pos, kind } => {
                    let _ = sim.designate_facility(*pos, *kind);
                }
                ReplayCommand::AssignDiscipleJob { id, job } => {
                    let _ = sim.assign_disciple_job(*id, *job);
                }
                ReplayCommand::RecruitOuterDisciple => {
                    let _ = sim.recruit_outer_disciple();
                }
                ReplayCommand::TriggerSectWar => {
                    let _ = sim.trigger_sect_war();
                }
                ReplayCommand::AscendImmortal => {
                    let _ = sim.ascend_to_immortal_realm();
                }
                ReplayCommand::TravelWorld(id) => {
                    let _ = sim.travel_world(id);
                }
                ReplayCommand::TakeCelestialExam => {
                    let _ = sim.take_celestial_exam();
                }
                ReplayCommand::ClaimOffice(id) => {
                    let _ = sim.claim_court_office(id);
                }
                ReplayCommand::PledgeCourtFaction(id) => {
                    let _ = sim.pledge_court_faction(id);
                }
                ReplayCommand::IssueEdict(kind) => {
                    let _ = sim.issue_heavenly_edict(*kind);
                }
                ReplayCommand::StartAuto(action) => {
                    let ids = sim.stable_id_map();
                    sim.replay_start_auto(action.to_action(&ids));
                }
                ReplayCommand::AutoSteps(steps) => {
                    for _ in 0..*steps {
                        sim.replay_step_auto();
                    }
                }
                ReplayCommand::CancelAuto => {
                    sim.replay_cancel_auto();
                }
                ReplayCommand::StartPursuit(target) => {
                    let _ = sim.start_poi_pursuit_inner(target.clone(), false);
                }
                ReplayCommand::EnterDiyuTrial { weapon_id } => {
                    let _ = sim.enter_diyu_underworld_trial_inner(weapon_id, false);
                }
                ReplayCommand::CompleteDiyuRevival => {
                    let _ = sim.complete_diyu_revival_inner(false);
                }
                ReplayCommand::DeathDrinkMengPo => {
                    let _ = sim.death_drink_meng_po_inner(false);
                }
                ReplayCommand::EmbarkSameWorldWanderer { spec, skip_years, retire_living } => {
                    let _ = sim.embark_same_world_wanderer_inner((**spec).clone(), *skip_years, *retire_living, false);
                }
                ReplayCommand::CompanionManage { comp_sid, act, arg_sid } => {
                    let _ = sim.companion_studio_action_inner(*comp_sid, act, *arg_sid, false);
                }
                ReplayCommand::NemesisVerdict { target, verdict } => {
                    if let Some(e) = sim.stable_id_map().get(target).copied() {
                        let _ = sim.nemesis_verdict(e, *verdict);
                    }
                }
                ReplayCommand::HarvestOrgan { target, kind } => {
                    if let Some(e) = sim.stable_id_map().get(target).copied() {
                        let _ = sim.harvest_organ(e, *kind);
                    }
                }
                ReplayCommand::RefineCorpsePuppet { target } => {
                    if let Some(e) = sim.stable_id_map().get(target).copied() {
                        let _ = sim.refine_corpse_puppet(e);
                    }
                }
                ReplayCommand::GraftOrgan { item } => {
                    if let Some(e) = sim.stable_id_map().get(item).copied() {
                        let _ = sim.graft_carried_organ(e);
                    }
                }
                ReplayCommand::PrisonAction(act) => {
                    let _ = sim.prison_action(*act);
                }
                ReplayCommand::ShackleCaptive { target } => {
                    if let Some(e) = sim.stable_id_map().get(target).copied() {
                        let _ = sim.shackle_captive(e);
                    }
                }
                ReplayCommand::CaptiveAction { target, act } => {
                    if let Some(e) = sim.stable_id_map().get(target).copied() {
                        let _ = sim.captive_action(e, *act);
                    }
                }
                ReplayCommand::SectDonateStones(n) => {
                    let _ = sim.sect_merit_donate_stones(*n);
                }
                ReplayCommand::SectDonateItem(item) => {
                    if let Some(e) = sim.stable_id_map().get(item).copied() {
                        let _ = sim.sect_merit_donate_item(e);
                    }
                }
                ReplayCommand::SectMeritExchange(idx) => {
                    let _ = sim.sect_merit_exchange(*idx);
                }
                ReplayCommand::OpenAuction => {
                    let _ = sim.open_auction();
                }
                ReplayCommand::AuctionBid { jump } => {
                    let _ = sim.auction_bid(*jump);
                }
                ReplayCommand::AuctionIntimidate => {
                    let _ = sim.auction_intimidate();
                }
                ReplayCommand::AuctionPass => {
                    let _ = sim.auction_pass();
                }
                ReplayCommand::AuctionConsign(item) => {
                    if let Some(e) = sim.stable_id_map().get(item).copied() {
                        let _ = sim.auction_consign(e);
                    }
                }
                ReplayCommand::AuctionStalkWinner(idx) => {
                    let _ = sim.auction_stalk_winner(*idx);
                }
                ReplayCommand::LearnSkillFromNpc { npc, skill } => {
                    if let Some(e) = sim.stable_id_map().get(npc).copied() {
                        let _ = sim.learn_skill_from_npc(e, *skill);
                    }
                }
                ReplayCommand::CreateCustomArt(spec) => {
                    let _ = sim.create_custom_art(spec.clone());
                }
                ReplayCommand::ReviseCustomArt(id) => {
                    let _ = sim.revise_custom_art(id);
                }
                ReplayCommand::TranscribeArtManual(id) => {
                    let _ = sim.transcribe_art_manual(id);
                }
                ReplayCommand::AdoptCustomMethod(id) => {
                    let _ = sim.adopt_custom_method(id);
                }
                ReplayCommand::ForgetCustomArt(id) => {
                    let _ = sim.forget_custom_art(id);
                }
                ReplayCommand::RenameCustomArt { id, name, callout } => {
                    let _ = sim.rename_custom_art(id, name, callout.as_deref());
                }
                ReplayCommand::SwapCustomArtPayload { art_id, old_payload, new_payload } => {
                    let _ = sim.swap_custom_art_payload(art_id, *old_payload, *new_payload);
                }
                ReplayCommand::FuseCustomArts { art_a, art_b, name } => {
                    let _ = sim.fuse_custom_arts(art_a, art_b, name.as_deref());
                }
                ReplayCommand::EngraveSectStele(art_id) => {
                    let _ = sim.engrave_sect_stele(art_id);
                }
                ReplayCommand::TeachCustomArt { art_id, target_sid } => {
                    let _ = sim.teach_custom_art_to_ally(art_id, *target_sid);
                }
                ReplayCommand::SealingArrayAction { array, act } => {
                    if let Some(e) = sim.stable_id_map().get(array).copied() {
                        let _ = sim.sealing_array_action(e, *act);
                    }
                }
                ReplayCommand::FormationAction { array, act } => {
                    if let Some(e) = sim.stable_id_map().get(array).copied() {
                        let _ = sim.formation_action(e, *act);
                    }
                }
                ReplayCommand::SocketItemByKind { item, gem_kind } => {
                    if let Some(e) = sim.stable_id_map().get(item).copied() {
                        let _ = sim.socket_item_by_kind_inner(e, gem_kind, false);
                    }
                }
                ReplayCommand::UnsocketGem { item, slot_idx } => {
                    if let Some(e) = sim.stable_id_map().get(item).copied() {
                        let _ = sim.unsocket_gem_inner(e, *slot_idx as usize, false);
                    }
                }
                ReplayCommand::EraseInscription { item, slot_idx } => {
                    if let Some(e) = sim.stable_id_map().get(item).copied() {
                        let _ = sim.erase_inscription_inner(e, *slot_idx as usize, false);
                    }
                }
                ReplayCommand::AncientPrisonerAction { prisoner, act } => {
                    if let Some(e) = sim.stable_id_map().get(prisoner).copied() {
                        let _ = sim.ancient_prisoner_action(e, *act);
                    }
                }
                ReplayCommand::RingSoulAction { ring, act } => {
                    if let Some(e) = sim.stable_id_map().get(ring).copied() {
                        let _ = sim.ring_soul_action_inner(e, *act, false);
                    }
                }
                ReplayCommand::PossessBody { target } => {
                    if let Some(e) = sim.stable_id_map().get(target).copied() {
                        let _ = sim.possess_body(e);
                    }
                }
                ReplayCommand::ReturnOriginalBody => {
                    let _ = sim.return_to_original_body();
                }
                ReplayCommand::SetMartialStance(stance) => {
                    let _ = sim.set_player_martial_stance(*stance);
                }
                ReplayCommand::SnatchSentientPill { pill } => {
                    if let Some(e) = sim.stable_id_map().get(pill).copied() {
                        let _ = sim.snatch_sentient_pill(e);
                    }
                }
                ReplayCommand::LureSentientPill { pill } => {
                    let _ = sim.lure_sentient_pill_by_sid_inner(*pill, false);
                }
                ReplayCommand::PonderStele { stele } => {
                    if let Some(e) = sim.stable_id_map().get(stele).copied() {
                        let _ = sim.ponder_stele(e);
                    }
                }
                ReplayCommand::EnterOverworld => {
                    let _ = sim.enter_overworld_with_step(0, 0, false);
                }
                ReplayCommand::EnterLocalTile => {
                    let _ = sim.enter_local_tile();
                }
                ReplayCommand::ToggleSwordFlight => {
                    let _ = sim.toggle_sword_flight();
                }
                ReplayCommand::DigWall(pos) => {
                    let _ = sim.dig_wall(*pos);
                }
                ReplayCommand::ConstructDongfu { pos, kind } => {
                    let _ = sim.construct_dongfu(*pos, *kind);
                }
                ReplayCommand::BuyLandDeed => {
                    let _ = sim.buy_land_deed();
                }
                ReplayCommand::UpgradeDongfuVein => {
                    let _ = sim.upgrade_dongfu_spirit_vein_inner(false);
                }
                ReplayCommand::HarvestDongfuVein => {
                    let _ = sim.harvest_dongfu_spirit_vein_inner(false);
                }
                ReplayCommand::AttuneDongfuResonance => {
                    let _ = sim.attune_dongfu_resonance_inner(false);
                }
                ReplayCommand::PayLandTax(id) => {
                    if let Some(e) = sim.stable_id_map().get(id).copied() {
                        let _ = sim.pay_land_tax(e);
                    }
                }
                ReplayCommand::StartGateChallenge => {
                    let _ = sim.start_gate_challenge();
                }
                ReplayCommand::EnterTournament => {
                    let _ = sim.enter_tournament();
                }
                ReplayCommand::VisitTeahouse => {
                    let _ = sim.visit_teahouse();
                }
                ReplayCommand::ImpostorAction { target, act } => {
                    if let Some(e) = sim.stable_id_map().get(target).copied() {
                        let _ = sim.impostor_action(e, *act);
                    }
                }
                ReplayCommand::ToggleSpeciesForm => {
                    let _ = sim.toggle_species_form_inner(false);
                }
                ReplayCommand::DevourMetal(id) => {
                    if let Some(e) = sim.stable_id_map().get(id).copied() {
                        let _ = sim.devour_metal_inner(e, false);
                    }
                }
                ReplayCommand::BondWielder(id) => {
                    if let Some(e) = sim.stable_id_map().get(id).copied() {
                        let _ = sim.bond_wielder_inner(e, false);
                    }
                }
                ReplayCommand::DetachWielder => {
                    let _ = sim.detach_wielder_inner(false);
                }
                ReplayCommand::WhisperWielderDao => {
                    let _ = sim.wielder_whisper_dao_inner(false);
                }
                ReplayCommand::StitchCorpse(id) => {
                    if let Some(e) = sim.stable_id_map().get(id).copied() {
                        let _ = sim.stitch_corpse_inner(e, false);
                    }
                }
                ReplayCommand::StokeFurnace(id) => {
                    if *id == 0 {
                        let _ = sim.stoke_furnace_inner(None, false);
                    } else if let Some(e) = sim.stable_id_map().get(id).copied() {
                        let _ = sim.stoke_furnace_inner(Some(e), false);
                    }
                }
                ReplayCommand::GhostPhase(dir) => {
                    let _ = sim.phase_step_inner(*dir, false);
                }
                ReplayCommand::CourtCorruption(act) => {
                    let _ = sim.court_corruption_inner(*act, false);
                }
                ReplayCommand::SculptVisage => {
                    let _ = sim.sculpt_visage_inner(false);
                }
                ReplayCommand::UnmaskHorrify => {
                    let _ = sim.unmask_horrify_inner(false);
                }
                ReplayCommand::WashSpiritSpring => {
                    let _ = sim.wash_spirit_spring_inner(false);
                }
                ReplayCommand::TravelProvincialArray(site_id) => {
                    let _ = sim.travel_provincial_array_inner(*site_id, false);
                }
                ReplayCommand::EnrollSect { faction, rank, peak } => {
                    let _ = sim.enroll_in_sect_inner(faction, *rank, *peak, false);
                }
                ReplayCommand::ContestPeakBudget(peak) => {
                    let _ = sim.contest_peak_budget_inner(*peak, false);
                }
                ReplayCommand::CouncilVote { motion, bribe_stones } => {
                    let _ = sim.council_vote_inner(*motion, *bribe_stones, false);
                }
                ReplayCommand::SectPolitics(act) => {
                    let _ = sim.sect_politics_act_inner(*act, false);
                }
                ReplayCommand::QuestAction { quest_id, claim } => {
                    if *claim {
                        let _ = sim.claim_quest_reward_inner(*quest_id, false);
                    } else {
                        let _ = sim.accept_quest_inner(*quest_id, false);
                    }
                }
                ReplayCommand::QuestBoardAction { act, quest_id, board_kind } => {
                    let _ = sim.quest_board_action_inner(act, *quest_id, board_kind, false);
                }
                ReplayCommand::AtlasIntelAction { act, rumor_id } => {
                    let _ = sim.atlas_intel_action_inner(act, *rumor_id, false);
                }
                ReplayCommand::ImperialAction(act) => {
                    let _ = sim.imperial_action_inner(*act, false);
                }
                ReplayCommand::AscensionPath(act) => {
                    let _ = sim.ascension_path_action_inner(*act, false);
                }
                ReplayCommand::TianjiAction(act) => {
                    let _ = sim.tianji_action_inner(*act, false);
                }
                ReplayCommand::WarDiplomacy(act) => {
                    let _ = sim.war_diplomacy_action_inner(*act, false);
                }
                ReplayCommand::NatalAlchemy(act) => {
                    let _ = sim.natal_alchemy_action_inner(*act, false);
                }
                ReplayCommand::MartialMedicine(act) => {
                    let _ = sim.martial_medicine_action_inner(*act, false);
                }
                ReplayCommand::EcologyPhenomena(act) => {
                    let _ = sim.ecology_action_inner(*act, false);
                }
                ReplayCommand::CelestialDiyu(act) => {
                    let _ = sim.celestial_diyu_action_inner(*act, false);
                }
                ReplayCommand::FurnitureAct { target, act } => {
                    let _ = sim.furniture_action_inner(*target, *act, false);
                }
                ReplayCommand::CropAction { crop, act } => {
                    if let Some(e) = sim.entity_by_id(StableId(*crop)) {
                        let _ = sim.crop_action_inner(e, *act, false);
                    }
                }
                ReplayCommand::MutationAct { act, mutation_id } => {
                    let _ = sim.mutation_action_inner(*act, mutation_id, false);
                }
                ReplayCommand::StorytellerAct { target, act } => {
                    let _ = sim.storyteller_action_inner(*target, *act, false);
                }
                ReplayCommand::DrinkingDuel { target } => {
                    let _ = sim.challenge_drinking_duel_inner(*target, false);
                }
                ReplayCommand::ToggleLightningGamble => {
                    let _ = sim.toggle_lightning_gamble(false);
                }
                ReplayCommand::RetemperGoldenCore => {
                    let _ = sim.retemper_golden_core(false);
                }
                ReplayCommand::BiguanSeclude(days) => {
                    let _ = sim.biguan_seclude(*days, false);
                }
                ReplayCommand::ToggleCultivationMode => {
                    let _ = sim.toggle_cultivation_mode(false);
                }
                ReplayCommand::AssembleManualSet(id) => {
                    let _ = sim.assemble_manual_set(id, false);
                }
                ReplayCommand::DeduceManualSet(id) => {
                    let _ = sim.deduce_incomplete_manual(id, false);
                }
                ReplayCommand::HarvestNode(target) => {
                    let _ = sim.harvest_node_inner(*target, false);
                }
                ReplayCommand::SearchTrapdoors => {
                    let _ = sim.search_nearby_secrets_inner(false);
                }
                ReplayCommand::ArchitectFloor { pos, tile } => {
                    let _ = sim.lay_architect_floor_inner(*pos, *tile, false);
                }
                ReplayCommand::ArchitectWall { pos, is_window } => {
                    let _ = sim.build_architect_wall_inner(*pos, *is_window, false);
                }
                ReplayCommand::PlaceFurnitureKit { item_sid, pos } => {
                    let _ = sim.place_furniture_kit_inner(*item_sid, *pos, false);
                }
                ReplayCommand::SetTutorialSafePractice(enabled) => {
                    sim.set_tutorial_safe_practice_inner(*enabled, false);
                }
                ReplayCommand::ContinueTutorialToSandbox => {
                    sim.continue_tutorial_in_sandbox_inner(false);
                }
                ReplayCommand::TutorialUiMilestone(tag) => {
                    sim.tutorial_ui_milestone_inner(tag, false);
                }
                ReplayCommand::ToggleItemLock(item_sid) => {
                    let _ = sim.toggle_item_lock_inner(*item_sid, false);
                }
                ReplayCommand::StoreItemInContainer { item, container } => {
                    let _ = sim.toggle_store_in_container_inner(*item, *container, false);
                }
                ReplayCommand::MoveStackToContainer {
                    item,
                    container,
                    whole_stack,
                } => {
                    let _ = sim.move_stack_to_container_inner(*item, *container, *whole_stack, false);
                }
                ReplayCommand::DepositWorldStorage {
                    chest,
                    item,
                    whole_stack,
                } => {
                    let _ = sim.deposit_to_world_storage_inner(*chest, *item, *whole_stack, false);
                }
                ReplayCommand::WithdrawWorldStorage {
                    chest,
                    item,
                    whole_stack,
                    dest_container,
                } => {
                    let _ = sim.withdraw_from_world_storage_inner(*chest, *item, *whole_stack, *dest_container, false);
                }
                ReplayCommand::DepositMatchingWorldStorage { chest } => {
                    let _ = sim.deposit_matching_to_world_storage_inner(*chest, false);
                }
                ReplayCommand::TakeAllWorldStorage {
                    chest,
                    dest_container,
                } => {
                    let _ = sim.take_all_from_world_storage_inner(*chest, *dest_container, false);
                }
                ReplayCommand::TransferWorldStorageCoin {
                    chest,
                    copper_delta,
                    low_stones_delta,
                } => {
                    let _ = sim.transfer_world_storage_coin_inner(*chest, *copper_delta, *low_stones_delta, false);
                }
                ReplayCommand::AutoSortContainers => {
                    let _ = sim.auto_sort_containers_inner(false);
                }
                ReplayCommand::AppraiseItem(item_sid) => {
                    let _ = sim.appraise_item_inner(*item_sid, false);
                }
                ReplayCommand::FishAtWater(pos) => {
                    let _ = sim.fish_at_water_inner(*pos, false);
                }
                ReplayCommand::MeditateChunk(steps) => {
                    let _ = sim.meditate_chunk_inner(*steps, false);
                }
                ReplayCommand::CultivateBodyChunk(steps) => {
                    let _ = sim.cultivate_body_chunk_inner(*steps, false);
                }
                ReplayCommand::CultivateSoulChunk(steps) => {
                    let _ = sim.cultivate_soul_chunk_inner(*steps, false);
                }
                ReplayCommand::SectEntranceTrial {
                    faction,
                    peak,
                    sweeper_tribute,
                } => {
                    let _ = sim.attempt_sect_entrance_trial_inner(faction, *peak, *sweeper_tribute, false);
                }
                ReplayCommand::SectEntranceTrialStyled { faction, peak, style } => {
                    let _ = sim.attempt_sect_entrance_trial_styled_inner(faction, *peak, *style, false);
                }
                ReplayCommand::SectTrialDialogAct { npc_sid, act, arg } => {
                    let _ = sim.sect_trial_dialog_act_inner(*npc_sid, act, arg, false);
                }
                ReplayCommand::SectTrialRivalFate { rival_sid, ruthless } => {
                    let _ = crate::sect_trials::handle_downed_rival_fate(&mut sim, *rival_sid, *ruthless, false);
                }
                ReplayCommand::PlayGuqin => {
                    let _ = sim.play_guqin_melody_inner(false);
                }
                ReplayCommand::PickpocketNpc(sid) => {
                    let target = sim
                        .world()
                        .iter_entities()
                        .find(|e| e.get::<StableId>().is_some_and(|s| s.0 == *sid))
                        .map(|e| e.id());
                    if let Some(t) = target {
                        let _ = sim.pickpocket_npc_inner(t, false);
                    }
                }
                ReplayCommand::CaseNpcPockets(npc_sid) => {
                    let _ = sim.case_npc_pockets_inner(*npc_sid, false);
                }
                ReplayCommand::PickpocketTarget { npc_sid, item_sid } => {
                    let _ = sim.pickpocket_target_inner(*npc_sid, *item_sid, false);
                }
                ReplayCommand::CrimeArrestChoice(choice) => {
                    let _ = sim.resolve_arrest_choice_inner(*choice, false);
                }
                ReplayCommand::ServeBrigSentence => {
                    let _ = sim.serve_brig_sentence_inner(false);
                }
                ReplayCommand::UsePrisonMasterKey => {
                    let _ = sim.use_prison_master_key_inner(false);
                }
                ReplayCommand::LaunderStolenItems { vendor_sid, item_sids } => {
                    let _ = sim.launder_stolen_items_inner(*vendor_sid, item_sids, false);
                }
                ReplayCommand::TakeSteleRubbing(target_sid) => {
                    let _ = sim.take_stele_rubbing_inner(*target_sid, false);
                }
                ReplayCommand::ForgeCounterfeitRelic(item_sid) => {
                    let _ = sim.forge_counterfeit_relic_inner(*item_sid, false);
                }
                ReplayCommand::AppraiseAnyItem(item_sid) => {
                    let _ = sim.appraise_any_item_inner(*item_sid, false);
                }
                ReplayCommand::RestylePlayerPortrait(ovr) => {
                    let _ = sim.restyle_player_portrait_inner(ovr.clone(), false);
                }
                ReplayCommand::EquipIntoBodySlot { part_idx, item_sid } => {
                    let _ = sim.equip_into_body_slot_inner(*part_idx as usize, *item_sid, false);
                }
                ReplayCommand::UnequipBodySlot(part_idx) => {
                    let _ = sim.unequip_body_slot_inner(*part_idx as usize, false);
                }
                ReplayCommand::BegForAlms => {
                    let _ = sim.beg_for_alms_inner(false);
                }
                ReplayCommand::EavesdropCrowd => {
                    let _ = sim.eavesdrop_crowd_secrets_inner(false);
                }
                ReplayCommand::TitleEpithetAct(act) => {
                    let _ = sim.title_epithet_action_inner(act.clone(), false);
                }
                ReplayCommand::PinNemesisAtlas(id) => {
                    let _ = sim.pin_nemesis_on_atlas_inner(*id, false);
                }
                ReplayCommand::ContractNemesisShadow(id) => {
                    let _ = sim.contract_nemesis_shadow_pavilion_inner(*id, false);
                }
                ReplayCommand::DialogueHeartDemonWhisper { npc_sid, whisper_idx } => {
                    let _ = sim.dialogue_heart_demon_whisper_inner(*npc_sid, *whisper_idx, false);
                }
                ReplayCommand::SwearOathClause { target_sid, kind, clause } => {
                    let _ = sim.swear_oath_clause_inner(*target_sid, *kind, *clause, false);
                }
                ReplayCommand::ImpartDaoDisciple { disciple_sid } => {
                    let _ = sim.impart_dao_to_disciple_inner(*disciple_sid, false);
                }
                ReplayCommand::EnshrineCarriedTablet => {
                    let _ = sim.enshrine_carried_tablet_inner(false);
                }
                ReplayCommand::OfferIncenseTablet { tablet_sid } => {
                    let _ = sim.offer_incense_to_tablet_inner(*tablet_sid, false);
                }
                ReplayCommand::ResolveObsessionAction { target_sid, embrace } => {
                    let _ = sim.resolve_obsession_action_inner(*target_sid, *embrace, false);
                }
                ReplayCommand::FactionWarBySlug { faction, act } => {
                    let _ = sim.faction_war_action_by_slug_inner(faction, act, false);
                }
                ReplayCommand::GuAct(act) => {
                    let _ = sim.gu_action_inner(*act, false);
                }
                ReplayCommand::ChartTimedPhenomenon(kind) => {
                    let _ = sim.chart_timed_phenomenon_inner(kind, false);
                }
                ReplayCommand::Phase8Act(act) => {
                    let _ = sim.phase8_action_inner(*act, false);
                }
                ReplayCommand::HeavenCourtAct(act) => {
                    let _ = sim.heaven_court_action_inner(act.clone(), false);
                }
                ReplayCommand::LivingBondResolve { event_id, choice } => {
                    let _ = sim.resolve_living_bond_event_inner(*event_id, *choice, false);
                }
                ReplayCommand::AssignHeirPath { heir_sid, path } => {
                    let _ = sim.assign_adult_heir_path_inner(*heir_sid, *path, false);
                }
                ReplayCommand::ClaimJadeLetter(id) => {
                    let _ = sim.claim_jade_letter_inner(*id, false);
                }
                ReplayCommand::ResolveDuelPact(idx) => {
                    let _ = sim.resolve_three_year_duel_pact_inner(*idx, false);
                }
                ReplayCommand::PlaceDuelBet { bet_on_self, wager } => {
                    let _ = sim.place_teahouse_duel_bet_inner(*bet_on_self, *wager, false);
                }
                ReplayCommand::StartLiveDuelPact(idx) => {
                    let _ = sim.start_live_three_year_duel_inner(*idx, false);
                }
                ReplayCommand::ConcedeHonorDuel => {
                    let _ = sim.concede_honor_duel_inner(false);
                }
                ReplayCommand::EmbodySectMember(sid) => {
                    let _ = sim.embody_sect_member_inner(*sid, false);
                }
                ReplayCommand::SectCommanderAct { act, arg1, arg2 } => {
                    let _ = sim.sect_commander_action_inner(act, *arg1, arg2, false);
                }
                ReplayCommand::SettleWithGlance(sid) => {
                    let _ = sim.settle_with_glance(*sid, false);
                }
                ReplayCommand::SpareBindLifeDebt(sid) => {
                    let _ = sim.spare_and_bind_debt(*sid, false);
                }
                ReplayCommand::CallInLifeDebt(id) => {
                    let _ = sim.call_in_life_debt(*id, false);
                }
                ReplayCommand::SilenceWitnessEvidence(id) => {
                    let _ = sim.silence_witness_evidence(*id, false);
                }
                ReplayCommand::ExposeHypocriteScandal => {
                    let _ = sim.expose_hypocrite_scandal(false);
                }
                ReplayCommand::SpawnBloodFeudAvenger(id) => {
                    let _ = sim.spawn_blood_feud_avenger(*id, false);
                }
                ReplayCommand::EnterWulinAssembly => {
                    let _ = sim.enter_wulin_assembly(false);
                }
                ReplayCommand::ExitWulinAssembly => {
                    let _ = sim.exit_wulin_assembly(false);
                }
                ReplayCommand::WulinBanquetAct(act) => {
                    let _ = sim.wulin_banquet_action(*act, false);
                }
                ReplayCommand::WulinDaoDebate => {
                    let _ = sim.wulin_dao_debate(false);
                }
                ReplayCommand::WulinCloudDuel => {
                    let _ = sim.wulin_cloud_duel_bout(false);
                }
                ReplayCommand::WulinClaimFiveGreats(title) => {
                    let _ = sim.wulin_claim_five_greats(*title, false);
                }
                ReplayCommand::FestivalReleaseLantern => {
                    let _ = sim.festival_release_lantern(false);
                }
                ReplayCommand::FestivalQingmingOffering => {
                    let _ = sim.festival_qingming_offering(false);
                }
                ReplayCommand::FestivalMidAutumnToast => {
                    let _ = sim.festival_mid_autumn_toast(false);
                }
                ReplayCommand::FestivalGhostTrade(offer) => {
                    let _ = sim.festival_ghost_market_trade(*offer, false);
                }
                ReplayCommand::PlayWeiqiMatch => {
                    let _ = sim.play_weiqi_match(false);
                }
                ReplayCommand::PlayMoonlitGuqinDuet => {
                    let _ = sim.play_moonlit_guqin_duet(false);
                }
                ReplayCommand::CarveCliffPoem { title, verse } => {
                    let _ = sim.carve_cliff_poem(title, verse, false);
                }
                ReplayCommand::AdmireCliffPoem(id) => {
                    let _ = sim.admire_cliff_poem(*id, false);
                }
                ReplayCommand::HiddenSweeperAct { sweeper_sid, humble } => {
                    let _ = sim.interact_hidden_sweeper(*sweeper_sid, *humble, false);
                }
                ReplayCommand::ImpartChuanGong(sid) => {
                    let _ = sim.impart_chuan_gong(*sid, false);
                }
                ReplayCommand::CarveInheritanceCave(ep) => {
                    let _ = sim.carve_inheritance_cave(ep, false);
                }
                ReplayCommand::ClaimInheritanceCave(id) => {
                    let _ = sim.claim_inheritance_cave(*id, false);
                }
            }
        }
        Ok(sim)
    }

    /// The replay log, if this world was generated (rather than built by hand).
    pub fn replay_log(&self) -> Option<&ReplayLog> {
        self.replay.as_ref()
    }

    /// `advance` repeatedly while the per-call turn budget is exhausted (bounded, so a world that
    /// never needs input can't hang the caller).
    pub fn advance_until_input(&mut self) -> AdvanceOutcome {
        const MAX_ADVANCES: u32 = 100;
        let mut outcome = AdvanceOutcome::BudgetExhausted;
        for _ in 0..MAX_ADVANCES {
            outcome = self.advance();
            if outcome != AdvanceOutcome::BudgetExhausted {
                break;
            }
        }
        outcome
    }

    fn stable_id_map(&mut self) -> BTreeMap<u64, Entity> {
        let world = self.world_mut();
        world.query::<(Entity, &StableId)>().iter(world).map(|(e, id)| (id.0, e)).collect()
    }
}

/// Sanitize saved entities against the currently loaded content registry & map bounds so
/// saves from older builds or removed optional mods load without panicking.
fn sanitize_entities_for_load(
    content: &ContentRegistry,
    custom_arts: &crate::dao_creation::CustomArtsRegistry,
    raw: &[EntitySave],
    map_w: i32,
    map_h: i32,
    fixups: &mut usize,
) -> Vec<EntitySave> {
    let mut out = Vec::with_capacity(raw.len());
    for entry in raw {
        if entry.creature.is_none()
            && !entry.player
            && !entry.commander_cursor
            && let Some(item_id) = entry.item.as_deref()
            && !content.items.contains_key(item_id)
        {
            *fixups += 1;
            continue;
        }
        let mut s = entry.clone();
        if let Some(pos) = s.pos {
            let clamped = GridPos::new(pos.x.clamp(0, map_w - 1), pos.y.clamp(0, map_h - 1));
            if clamped != pos {
                s.pos = Some(clamped);
                *fixups += 1;
            }
        }
        if let Some(cid) = s.creature.as_deref()
            && !content.creatures.contains_key(cid)
        {
            let fallback = if s.hostile_ai && content.creatures.contains_key("bandit") {
                "bandit"
            } else if content.creatures.contains_key("villager") {
                "villager"
            } else {
                content.creatures.keys().next().map(String::as_str).unwrap_or("villager")
            };
            s.creature = Some(fallback.to_string());
            *fixups += 1;
        }
        if let Some(ref mut root) = s.spirit_root
            && !content.spirit_roots.contains_key(&root.0)
        {
            let fallback = if content.spirit_roots.contains_key("mortal_waste") {
                "mortal_waste"
            } else {
                content.spirit_roots.keys().next().map(String::as_str).unwrap_or("mortal_waste")
            };
            root.0 = fallback.to_string();
            *fixups += 1;
        }
        if let Some(ref mut muts) = s.mutations {
            let before = muts.0.len();
            muts.0.retain(|id| content.mutations.contains_key(id));
            *fixups += before - muts.0.len();
        }
        if let Some(ref mut phys) = s.physiques {
            let before = phys.0.len();
            phys.0.retain(|id| content.physiques.contains_key(id));
            *fixups += before - phys.0.len();
        }
        if let Some(ref mut techs) = s.techniques {
            let before = techs.0.len();
            techs.0.retain(|id| {
                content.techniques.contains_key(id) || custom_arts.techniques.contains_key(id)
            });
            *fixups += before - techs.0.len();
        }
        out.push(s);
    }
    out
}

/// Spawn saved entities and wire up their references to each other. Returns stable id -> entity.
pub(crate) fn spawn_entities(world: &mut World, entities: &[EntitySave]) -> BTreeMap<u64, Entity> {
    // Pass 1: every entity with its plain components.
    let mut ids = BTreeMap::new();
    for saved in entities {
        let entity = spawn_saved(world, saved);
        ids.insert(saved.id, entity);
    }
    // Pass 2: entity references (equipment, inventory, intents).
    let resolve = |id: &u64| ids.get(id).copied();
    for saved in entities {
        let entity = ids[&saved.id];
        let body_opt = saved.body.as_ref().map(|parts| {
            let mut body_parts: Vec<BodyPart> = parts
                .iter()
                .map(|p| BodyPart {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    kind: p.kind.clone(),
                    equipped: p.equipped.as_ref().and_then(resolve),
                    internal: p.internal,
                    condition: p.condition,
                })
                .collect();
            if let Some(creature_kind) = saved.creature.as_deref() {
                let extra_accessories: Vec<BodyPart> = world
                    .get_resource::<ContentRegistry>()
                    .and_then(|reg| {
                        let cdef = reg.creatures.get(creature_kind)?;
                        let plan = reg.body_plans.get(cdef.body.as_deref()?)?;
                        Some(
                            plan.parts
                                .iter()
                                .filter(|bp| {
                                    !bp.internal
                                        && matches!(bp.kind.as_str(), "waist" | "ring")
                                        && !body_parts.iter().any(|existing| existing.id == bp.id)
                                })
                                .map(|bp| BodyPart {
                                    id: bp.id.clone(),
                                    name: bp.name.clone(),
                                    kind: bp.kind.clone(),
                                    equipped: None,
                                    internal: false,
                                    condition: PartCondition::Healthy,
                                })
                                .collect(),
                        )
                    })
                    .unwrap_or_default();
                if !extra_accessories.is_empty() {
                    let insert_at = body_parts
                        .iter()
                        .position(|p| p.internal)
                        .unwrap_or(body_parts.len());
                    body_parts.splice(insert_at..insert_at, extra_accessories);
                }
            }
            Body { parts: body_parts }
        });
        let mut e = world.entity_mut(entity);
        if let Some(body) = body_opt {
            e.insert(body);
        }
        if let Some(inv) = &saved.inventory {
            e.insert(Inventory { items: inv.items.iter().filter_map(resolve).collect(), capacity: inv.capacity });
        }
        if saved.creature.is_some() || saved.commander_cursor {
            e.insert(Intent(saved.intent.map(|a| a.to_action(&ids))));
        }
    }
    ids
}

pub(crate) fn save_entity(world: &World, id: u64, e: Entity) -> EntitySave {
    let stable_of = |x: Entity| stable(world, x);
    EntitySave {
        id,
        pos: world.get::<GridPos>(e).copied(),
        name: world.get::<DisplayName>(e).map(|n| n.0.clone()),
        proper_name: world.get::<ProperName>(e).is_some(),
        appearance: world.get::<Appearance>(e).cloned(),
        creature: world.get::<CreatureKind>(e).map(|k| k.0.clone()),
        item: world.get::<ItemKind>(e).map(|k| k.0.clone()),
        energy: world.get::<Energy>(e).copied(),
        health: world.get::<Health>(e).copied(),
        combat: world.get::<Combat>(e).copied(),
        faction: world.get::<Faction>(e).cloned(),
        vision: world.get::<Vision>(e).copied(),
        has_viewshed: world.get::<Viewshed>(e).is_some(),
        blocks: world.get::<BlocksMovement>(e).is_some(),
        player: world.get::<DirectPlayerControl>(e).is_some(),
        hostile_ai: world.get::<HostileAi>(e).is_some(),
        dead: world.get::<Dead>(e).is_some(),
        meditating: world.get::<Meditating>(e).is_some(),
        intent: world.get::<Intent>(e).and_then(|i| i.0).map(|a| RecordedAction::from_action(world, a)),
        travel: world.get::<AutoTravel>(e).and_then(|t| t.0),
        has_travel: world.get::<AutoTravel>(e).is_some(),
        body: world.get::<Body>(e).map(|b| {
            b.parts
                .iter()
                .map(|p| BodyPartSave {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    kind: p.kind.clone(),
                    equipped: p.equipped.map(stable_of),
                    internal: p.internal,
                    condition: p.condition,
                })
                .collect()
        }),
        inventory: world
            .get::<Inventory>(e)
            .map(|i| InventorySave { items: i.items.iter().map(|x| stable_of(*x)).collect(), capacity: i.capacity }),
        cultivation: world.get::<Cultivation>(e).cloned(),
        qi: world.get::<Qi>(e).copied(),
        techniques: world.get::<Techniques>(e).cloned(),
        mutations: world.get::<Mutations>(e).cloned(),
        charges: world.get::<Charges>(e).copied(),
        instance: world.get::<ItemInstance>(e).cloned(),
        explore: world.get::<crate::explore::AutoExplore>(e).cloned(),
        realm_guardian: world.get::<crate::dungeon::RealmGuardian>(e).is_some(),
        persona: world.get::<Persona>(e).copied(),
        portrait: world.get::<Portrait>(e).cloned(),
        neutral_ai: world.get::<NeutralAi>(e).is_some(),
        home: world.get::<Home>(e).copied(),
        traits: world.get::<PersonalityTraits>(e).cloned(),
        persona_stats: world.get::<crate::persona_stats::PersonaStats>(e).copied(),
        destiny_fate: world.get::<crate::destiny::DestinyFate>(e).cloned(),
        spirit_root: world.get::<SpiritRoot>(e).cloned(),
        companion: world.get::<Companion>(e).copied(),
        is_mercenary: world.get::<MercenaryTag>(e).is_some(),
        romance_pref: world.get::<RomancePref>(e).copied(),
        physiques: world.get::<InnatePhysiques>(e).cloned(),
        three_paths: world.get::<ThreePaths>(e).copied(),
        dao_mastery: world.get::<DaoMastery>(e).cloned(),
        pill_toxicity: world.get::<PillToxicity>(e).copied(),
        placed_formation: world.get::<PlacedFormation>(e).cloned(),
        aura_stance: world.get::<AuraStance>(e).copied(),
        spirit_tablet: world.get::<SpiritTablet>(e).cloned(),
        spirit_crop: world.get::<SpiritCrop>(e).cloned(),
        commander_cursor: world.get::<crate::sect::CommanderCursor>(e).is_some(),
        colonist_ai: world.get::<crate::sect::ColonistAi>(e).cloned(),
        wallet: world.get::<Wallet>(e).cloned(),
        skills: world.get::<crate::skills::LearnedSkills>(e).cloned(),
        nemesis: world.get::<crate::nemesis::NemesisMark>(e).map(|m| m.0),
        corpse: world.get::<Corpse>(e).copied(),
        grafted_organs: world.get::<GraftedOrgans>(e).cloned(),
        corpse_puppet: world.get::<CorpsePuppet>(e).cloned(),
        meridian_seal: world.get::<MeridianSeal>(e).cloned(),
        prison_door: world.get::<PrisonDoor>(e).cloned(),
        prison_warden: world.get::<PrisonWarden>(e).cloned(),
        caged_captive: world.get::<CagedCaptive>(e).cloned(),
        elemental_damage: world.get::<ElementalDamageTaken>(e).cloned(),
        ancient_prisoner: world.get::<AncientPrisoner>(e).cloned(),
        sentient_pill: world.get::<SentientPill>(e).cloned(),
        qi_mishap: world.get::<QiMishap>(e).copied(),
        overworld_roving: world.get::<OverworldRovingRef>(e).copied(),
        placed_structure: world.get::<PlacedStructure>(e).copied(),
        tax_collector: world.get::<LandTaxCollector>(e).cloned(),
        honor_duelist: world.get::<HonorDuelist>(e).cloned(),
        impostor: world.get::<ImpostorState>(e).cloned(),
        non_human: world.get::<crate::species::NonHumanState>(e).cloned(),
        hidden_non_human: world.get::<crate::non_human_world::HiddenNonHuman>(e).cloned(),
        swim_state: world.get::<SwimState>(e).copied(),
        bathhouse_buff: world.get::<BathhouseBuff>(e).copied(),
        placed_furniture: world.get::<PlacedFurniture>(e).cloned(),
        harvest_node: world.get::<HarvestableNode>(e).cloned(),
        feng_shui_exposure: world.get::<FengShuiExposure>(e).copied(),
        npc_schedule: world.get::<NpcSchedule>(e).copied(),
        pursuit: world.get::<crate::poi_directory::ActivePursuit>(e).cloned(),
        fallen_wallet: world.get::<crate::continuity::FallenRemainsWallet>(e).copied(),
        companion_order: world.get::<crate::companions::CompanionOrder>(e).cloned(),
        construct_puppet: world.get::<ConstructPuppet>(e).cloned(),
        tamed_beast: world.get::<TamedBeast>(e).cloned(),
        combat_status: world.get::<CombatStatus>(e).copied(),
        rival_expedition: world.get::<RivalExpeditionMember>(e).cloned(),
        earned_titles: world.get::<crate::titles_epithets::EarnedTitles>(e).cloned(),
        artifact_avatar: world.get::<crate::natal_alchemy::ArtifactSpiritAvatar>(e).copied(),
        multi_footprint: world.get::<MultiTileFootprint>(e).copied(),
        wildlife_ai: world.get::<WildlifeAi>(e).cloned(),
        old_monster: world.get::<DisguisedOldMonster>(e).cloned(),
        auction_guest: world.get::<AuctionGuest>(e).copied(),
        tactical: world.get::<TacticalState>(e).cloned(),
        signature_companion: world.get::<SignatureCompanionMark>(e).map(|m| m.0),
        original_vessel: world.get::<OriginalVessel>(e).copied(),
        martial_choreography: world.get::<crate::martial_arts::MartialChoreography>(e).cloned(),
    }
}

fn spawn_saved(world: &mut World, s: &EntitySave) -> Entity {
    let mut e = world.spawn(StableId(s.id));
    macro_rules! opt {
        ($field:expr) => {
            if let Some(v) = $field.clone() {
                e.insert(v);
            }
        };
    }
    opt!(s.pos);
    opt!(s.name.as_ref().map(|n| DisplayName(n.clone())));
    opt!(s.appearance);
    opt!(s.creature.as_ref().map(|k| CreatureKind(k.clone())));
    opt!(s.item.as_ref().map(|k| ItemKind(k.clone())));
    opt!(s.energy);
    opt!(s.health);
    opt!(s.combat);
    opt!(s.faction);
    opt!(s.vision);
    opt!(s.cultivation);
    opt!(s.qi);
    opt!(s.techniques);
    opt!(s.mutations);
    opt!(s.charges);
    opt!(s.instance);
    opt!(s.explore);
    opt!(s.persona);
    opt!(s.portrait);
    opt!(s.home);
    opt!(s.traits);
    opt!(s.persona_stats);
    opt!(s.destiny_fate);
    opt!(s.spirit_root);
    opt!(s.companion);
    opt!(s.romance_pref);
    opt!(s.physiques);
    opt!(s.three_paths);
    opt!(s.dao_mastery);
    opt!(s.pill_toxicity);
    opt!(s.placed_formation);
    opt!(s.aura_stance);
    opt!(s.spirit_tablet);
    opt!(s.spirit_crop);
    opt!(s.colonist_ai);
    opt!(s.wallet);
    opt!(s.skills);
    opt!(s.nemesis.map(crate::nemesis::NemesisMark));
    opt!(s.corpse);
    opt!(s.grafted_organs);
    opt!(s.corpse_puppet);
    opt!(s.meridian_seal);
    opt!(s.prison_door);
    opt!(s.prison_warden);
    opt!(s.caged_captive);
    opt!(s.elemental_damage);
    opt!(s.ancient_prisoner);
    opt!(s.sentient_pill);
    opt!(s.qi_mishap);
    opt!(s.overworld_roving);
    opt!(s.placed_structure);
    opt!(s.tax_collector);
    opt!(s.honor_duelist);
    opt!(s.impostor);
    opt!(s.non_human);
    opt!(s.hidden_non_human);
    opt!(s.swim_state);
    opt!(s.bathhouse_buff);
    opt!(s.placed_furniture);
    opt!(s.harvest_node);
    if s.harvest_node.is_some() {
        e.remove::<BlocksMovement>();
    }
    opt!(s.feng_shui_exposure);
    opt!(s.npc_schedule);
    opt!(s.pursuit);
    opt!(s.fallen_wallet);
    opt!(s.companion_order);
    opt!(s.construct_puppet);
    opt!(s.tamed_beast);
    opt!(s.combat_status);
    opt!(s.rival_expedition);
    opt!(s.earned_titles);
    opt!(s.artifact_avatar);
    opt!(s.multi_footprint);
    opt!(s.wildlife_ai);
    opt!(s.old_monster);
    opt!(s.auction_guest);
    opt!(s.tactical);
    if let Some(cid) = s.signature_companion {
        e.insert(SignatureCompanionMark(cid));
    }
    opt!(s.original_vessel);
    opt!(s.martial_choreography);
    if s.commander_cursor {
        e.insert(crate::sect::CommanderCursor);
    }
    if s.is_mercenary {
        e.insert(MercenaryTag);
    }
    if s.neutral_ai {
        e.insert(NeutralAi);
    }
    if s.realm_guardian {
        e.insert(crate::dungeon::RealmGuardian);
    }
    if s.has_travel {
        e.insert(AutoTravel(s.travel));
    }
    if s.has_viewshed {
        e.insert(Viewshed::default());
    }
    if s.proper_name {
        e.insert(ProperName);
    }
    if s.blocks {
        e.insert(BlocksMovement);
    }
    if s.player {
        e.insert(DirectPlayerControl);
    }
    if s.hostile_ai {
        e.insert(HostileAi);
    }
    if s.dead {
        e.insert(Dead);
    }
    if s.meditating {
        e.insert(Meditating);
    }
    e.id()
}
