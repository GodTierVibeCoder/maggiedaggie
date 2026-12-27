//! V2.8 + V5.10 + v0.5.30 20-Chapter Tutorial Academy, Side-by-Side Live Example Chambers,
//! Safe Practice Protection, Visual Tile/HUD/Studio Pulse Targets, 22 Smart Dao Tips, and 45-Entry Dao Compendium.

use crate::components::*;
use crate::content::ContentRegistry;
use crate::dungeon::Dungeon;
use crate::fov::TileSet;
use crate::grid::{Direction, GridPos, Tile, TileMap};
use crate::natal_alchemy::NatalAlchemyAction;
use crate::save::ReplayCommand;
use crate::sim::{ActiveBiome, Simulation, ZoneName};
use crate::surfaces::{SurfaceCell, SurfaceKind, SurfaceMap};
use crate::systems::{GameTime, PlayerVision, push_log};
use crate::world_sim::WorldState;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

pub const BIT_TALK_ELDER: u8 = 1 << 0;
pub const BIT_MEDITATE: u8 = 1 << 1;
pub const BIT_ENTER_CAVERN: u8 = 1 << 2;
pub const BIT_COMBAT_TECH: u8 = 1 << 3;
pub const BIT_LOOT_PILL: u8 = 1 << 4;
pub const BIT_OVERWORLD: u8 = 1 << 5;
pub const ALL_STEPS_MASK: u8 = 0b0011_1111;

pub const MS_BREAKTHROUGH_ATTEMPTED: u64 = 1 << 0;
pub const MS_HARVESTED_NODE: u64 = 1 << 1;
pub const MS_CAULDRON_BREWED: u64 = 1 << 2;
pub const MS_FENG_SHUI_OVERLAY: u64 = 1 << 3;
pub const MS_ARCHITECT_OR_KIT: u64 = 1 << 4;
pub const MS_PROBED_OR_INSPECTED_NPC: u64 = 1 << 5;
pub const MS_SOCIAL_OR_QUEST_PANEL: u64 = 1 << 6;
pub const MS_OPENED_WORLD_ATLAS: u64 = 1 << 7;
pub const MS_SOUL_ART_USED: u64 = 1 << 8;
pub const MS_TALKED_NPC: u64 = 1 << 9;
// v0.5.20 Phase 6: Advanced Masterclasses (renumbered sequentially in v0.5.30)
pub const MS_ELEMENTAL_OR_STEAM: u64 = 1 << 10;
pub const MS_DIANXUE_OR_MEDICINE: u64 = 1 << 11;
pub const MS_STALL_HAGGLE_OR_CART: u64 = 1 << 12;
pub const MS_AUTO_BAG_OR_LOCK: u64 = 1 << 13;
pub const MS_FARM_PLOT: u64 = 1 << 14;
pub const MS_SECT_TRIAL: u64 = 1 << 15;
pub const MS_SECT_PANEL: u64 = 1 << 16;
pub const MS_FORMATION_OR_SIEGE: u64 = 1 << 17;
pub const MS_CUSTOM_ART: u64 = 1 << 18;
pub const MS_NATAL_FABAO: u64 = 1 << 19;
pub const MS_TIANJI_MASK_OR_RUMOR: u64 = 1 << 20;
pub const MS_AUCTION_BID: u64 = 1 << 21;
pub const MS_SEALING_FLAG: u64 = 1 << 22;
pub const MS_BODY_LIMIT_BREAK: u64 = 1 << 23;
pub const MS_ZERO_QI_MARTIAL: u64 = 1 << 24;
pub const MS_CLAN_OR_GATE: u64 = 1 << 25;
// v0.5.30 Tutorial Overhaul: Track 2 & 3 additions
pub const MS_SECT_COMMANDER_ACTION: u64 = 1 << 26;
pub const MS_SPECIES_OR_XINMO_ACT: u64 = 1 << 27;
pub const MS_HEAVEN_OR_DIYU_ACT: u64 = 1 << 28;
// v0.5.30 Phase 3: Track 1 & 2 additions
pub const MS_WEATHER_INN_OR_FESTIVAL: u64 = 1 << 29;
pub const MS_MARTIAL_CHOREOGRAPHY: u64 = 1 << 30;
pub const MS_GOLDEN_CORE_OR_MANUAL: u64 = 1 << 31;
// v0.5.30 Tutorial Fleshing-Out Pass (Ch. 19-20)
pub const MS_CRIME_OR_STEALTH: u64 = 1 << 32;
pub const MS_CAPTIVE_ACTION: u64 = 1 << 33;
pub const MS_OATH_DISCIPLE_OR_TABLET: u64 = 1 << 34;
pub const MS_FORBIDDEN_ORGAN: u64 = 1 << 35;
pub const MS_COMPANION_ACTION: u64 = 1 << 36;
pub const MS_DUEL_OR_PILL_LURE: u64 = 1 << 37;

fn default_chapter() -> u8 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JitDaoTipView {
    pub id: &'static str,
    pub title: &'static str,
    pub body: &'static str,
    pub compendium_cat: i32,
    pub compendium_query: &'static str,
}

const JIT_TIPS: [JitDaoTipView; 22] = [
    JitDaoTipView {
        id: "breakthrough_gate",
        title: "Breakthrough Gate Nearby",
        body: "Reach full stage progress AND check the Dao Mastery + Heart-Demon requirements inside Cult ('v') before challenging your bottleneck.",
        compendium_cat: 2,
        compendium_query: "Breakthrough",
    },
    JitDaoTipView {
        id: "first_curio",
        title: "Procedural [CURIO] Relic Found!",
        body: "This item carries a rare Qud-style power paired with a quirk or drawback. Inspect it inside Inventory ('i') or Trade to read both before equipping.",
        compendium_cat: 3,
        compendium_query: "Curios",
    },
    JitDaoTipView {
        id: "first_nemesis",
        title: "A Rival Remembers You",
        body: "A scarred foe has entered the Nemesis Pyramid ('F8'). Pin them on the World Atlas, forge a Blood-Brother oath, or hire a Shadow Contract before they ambush you.",
        compendium_cat: 5,
        compendium_query: "Nemesis",
    },
    JitDaoTipView {
        id: "crime_and_masks",
        title: "Bounty Heat & Social Masks",
        body: "Unmasked crimes above 100c trigger Tianji Scarlet Bounties and guard checkpoints. Equip a Silk Veil, Porcelain Fox Mask, or Thousand-Faces Mask to shield your true name.",
        compendium_cat: 5,
        compendium_query: "Mask",
    },
    JitDaoTipView {
        id: "secret_realm",
        title: "Combinatorial Secret Realm",
        body: "Every Secret Realm rolls a unique Ancient Law, Puzzle, Guardian Mutator, and Reward Focus. Open the Jianghu Almanac ('Shift+L') to review active realm rules.",
        compendium_cat: 2,
        compendium_query: "Almanac",
    },
    JitDaoTipView {
        id: "overworld_and_events",
        title: "Overworld Travel & Organic Encounters",
        body: "Use the World Atlas ('M') to chart roads, weather, and rumor pins. Road travel, town strolls, and checkpoints pause Auto-Travel cleanly when encounters fire.",
        compendium_cat: 2,
        compendium_query: "Organic",
    },
    JitDaoTipView {
        id: "sect_founding",
        title: "Sect Founded: Commander Mode",
        body: "Open Sect Hub ('F6') to screen Gate Applicants for rival spies, assign Peaks and disciple jobs, launch expeditions, or temporarily embody any disciple directly.",
        compendium_cat: 5,
        compendium_query: "Sect Commander",
    },
    JitDaoTipView {
        id: "auction_and_night_market",
        title: "Auction Hall & Nocturnal Ghost Market",
        body: "Step inside the physical 30x22 Grand Velvet Auction Hall in Market Towns to bid on rare curios, or speak with a Shadow Broker after dusk for Ghost Market barters.",
        compendium_cat: 4,
        compendium_query: "Auction Hall",
    },
    JitDaoTipView {
        id: "heart_demon_high",
        title: "Heart-Demon Warning (50+)",
        body: "High Heart-Demon pressure risks deviation during breakthroughs and invites inner-demon clones. Soak in hot springs, calm your mind with a Guqin, or take clarity pills.",
        compendium_cat: 2,
        compendium_query: "Heart",
    },
    JitDaoTipView {
        id: "ascension_or_diyu",
        title: "Upper Realms & Living Diyu",
        body: "Press 'U' for the 4 Immortal Continents, Mystical Clan Trials, and Celestial Court; press ']' to inspect Ten-Hall Diyu, Meng Po's Cauldron, and Six-Paths Reincarnation.",
        compendium_cat: 5,
        compendium_query: "Diyu",
    },
    JitDaoTipView {
        id: "weather_shift",
        title: "Weather Shift & 7-Day Forecast",
        body: "Rainstorms wet tiles and boost Water/Lightning; Thunderstorms charge tribulations; Spirit-Tide Mist lifts Qi gain +20%. Check the 7-day forecast in Jianghu Almanac ('Shift+L').",
        compendium_cat: 2,
        compendium_query: "Weather",
    },
    JitDaoTipView {
        id: "golden_core_prep",
        title: "Foundation Peak: Golden Core Crucible",
        body: "Before forming your Golden Core, stack Spirit Vein, Feng Shui harmony, clean Meridians, and Biguan Seclusion inside Cult ('v') to aim for a Grade 1-3 Core (or Grade 0 Dao Core!).",
        compendium_cat: 2,
        compendium_query: "Golden Core",
    },
    JitDaoTipView {
        id: "first_canjuan",
        title: "Torn Manual (Canjuan) Found!",
        body: "Collect all 3 Upper/Middle/Lower fragments to assemble a complete scripture inside Cult ('v') -> Scriptures & Arts, or risk Deducing it early (watch out for Qi Deviation!).",
        compendium_cat: 2,
        compendium_query: "Canjuan",
    },
    JitDaoTipView {
        id: "first_enchou",
        title: "En-Chou Debt or Feud Recorded!",
        body: "Check Character Profile ('f') -> Bonds to track Life Debts (En), Blood Feuds (Chou), Face (Mianzi), and secret Weijunzi evidence before enemies mature into avengers.",
        compendium_cat: 5,
        compendium_query: "En-Chou",
    },
    JitDaoTipView {
        id: "first_storage_container",
        title: "Storage Ring / Pouch Acquired!",
        body: "Open Inventory ('i') and click the Storage Strip or 'Split' to browse inside your rings and pouches, drag/move stacks, or hit 'Auto-Bag' to cut carry weight fast.",
        compendium_cat: 3,
        compendium_query: "Split Storage",
    },
    JitDaoTipView {
        id: "annual_festival",
        title: "Annual Festival Day!",
        body: "Annual festivals refresh every cultivation year with sky lantern riddles, ancestral offerings, Mid-Autumn Crucible bonuses, and midnight Ghost Market stalls.",
        compendium_cat: 2,
        compendium_query: "Weather",
    },
    JitDaoTipView {
        id: "first_companion",
        title: "Party Companion Joined!",
        body: "Open Party Studio ('F4' / 'Shift+C') to set Tactical Doctrines (which sync to Martial Stances!), click Share Healing Pills, or transmit Qi via Chuan Gong.",
        compendium_cat: 5,
        compendium_query: "Companions",
    },
    JitDaoTipView {
        id: "first_captive",
        title: "Captive Shackled in Chains",
        body: "Open Nemesis Pyramid ('F8') -> Captive Cells beside your prisoner to Interrogate for secrets, Ransom to their clan, Indoctrinate, or Release in mercy.",
        compendium_cat: 5,
        compendium_query: "Captives",
    },
    JitDaoTipView {
        id: "first_qi_mishap",
        title: "Qi Mishap Active!",
        body: "Click the pulsing Qi Mishap badge on your HUD to open the Almanac Duel Desk. Reversed Meridians invert steps but boost technique power +35%; Leaky Sword-Qi slices nearby walls and sleeves.",
        compendium_cat: 1,
        compendium_query: "Qi Mishaps",
    },
    JitDaoTipView {
        id: "first_oath_or_disciple",
        title: "Heart-Demon Oath, Disciple or Spirit Tablet",
        body: "Open Clan & Lineage ('t') to track active Heart-Demon Oaths (and loophole clauses), Impart Dao to Personal Disciples, or offer incense at Ancestral Spirit Tablets.",
        compendium_cat: 5,
        compendium_query: "Heart-Demon Oaths",
    },
    JitDaoTipView {
        id: "first_forbidden_organ",
        title: "Forbidden Organ Alchemy",
        body: "Open Physician ('Shift+P') to inspect harvested Spirit Roots, Golden Cores, meridian graft risk, Aura-Veil provenance, and Corpse Thrall refinement.",
        compendium_cat: 6,
        compendium_query: "Forbidden Organ",
    },
    JitDaoTipView {
        id: "first_runaway_pill",
        title: "Runaway Sentient Elixir!",
        body: "A top-grade elixir grew ginseng legs and bolted! Open Fabao & Cauldron ('Shift+N') to cast Spirit-Scent Lure (15 Qi) or Snatch it adjacent before it triggers a province-wide rumor chain.",
        compendium_cat: 1,
        compendium_query: "Runaway Pills",
    },
];

#[derive(Resource, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TutorialState {
    pub active: bool,
    pub completed: bool,
    pub completed_mask: u8,
    #[serde(default = "default_chapter")]
    pub chapter: u8,
    #[serde(default)]
    pub academy_mode: bool,
    #[serde(default)]
    pub safe_practice: bool,
    #[serde(default)]
    pub milestone_flags: u64,
    #[serde(default)]
    pub shown_jit_tips: std::collections::BTreeSet<String>,
    #[serde(default)]
    pub active_jit_tip_id: Option<String>,
}

impl Default for TutorialState {
    fn default() -> Self {
        Self {
            active: false,
            completed: false,
            completed_mask: 0,
            chapter: 1,
            academy_mode: false,
            safe_practice: false,
            milestone_flags: 0,
            shown_jit_tips: std::collections::BTreeSet::new(),
            active_jit_tip_id: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TutorialChapterInfo {
    pub chapter: u8,
    pub track: u8,
    pub track_order: u8,
    pub title: &'static str,
    pub difficulty: &'static str,
    pub summary: &'static str,
    pub live_example: &'static str,
    pub can_continue_sandbox: bool,
    pub steps: &'static [&'static str],
}

const CH1_STEPS: [&str; 6] = [
    "Right-click the glowing Mentor Elder and choose Talk.",
    "Press 'm' (or open Cult 'v') to Meditate and gather Qi.",
    "Follow the gold beacon to the glowing '>' Cavern Stairs near Willow Ford square and press '>' (Shift+.) to enter Floor 2.",
    "Attack a cave beast or press '1' to cast your Technique.",
    "Press 'g' to loot the glowing [CURIO] blade & pill, then open Inventory ('i') to equip and inspect its curio traits.",
    "Climb back up '<' to the surface and press Tab to enter the Overworld.",
];

const CH1_STEPS_MOBILE: [&str; 6] = [
    "Use the D-Pad to walk beside Mentor Elder and tap 'Talk' (or tap them).",
    "Tap '☰ Menus -> Med' (or 'Cult') to Meditate and gather Qi.",
    "Follow the gold beacon to the glowing '>' Cavern Stairs near Willow Ford square and tap 'Descend' for Floor 2.",
    "Bump a cave beast with the D-Pad or tap hotbar slot [1] to cast your Technique.",
    "Loot the glowing [CURIO] blade & pill ('Get'), then tap 'Inv' to equip and inspect its curio traits.",
    "Stand on '<' and tap 'Ascend', then tap '☰ Menus -> Map' to enter the Overworld.",
];

const GUIDED_STEPS: [&str; 6] = [
    "Right-click the glowing Elder or Guide nearby and choose Talk.",
    "Press 'm' to Meditate or open Cult ('v') to gather Qi & inspect your Meridians.",
    "Step onto the glowing '>' Cavern Stairs nearby and press '>' (Shift+.) to descend to Floor 2.",
    "Try Martial Stances ('H'), then attack a cave beast or press '1' to cast your Technique.",
    "Press 'g' to loot an item, then open Inventory ('i') to equip, use, or inspect [CURIO] gear & Storage.",
    "Climb '<' back to the surface and press Tab for the Overworld (use 'M' Atlas & 'Shift+L' Almanac anytime).",
];

const GUIDED_STEPS_MOBILE: [&str; 6] = [
    "Walk beside the glowing Elder or Guide with the D-Pad and tap 'Talk'.",
    "Tap 'Cult' to Meditate and gather Qi (or inspect your Meridians).",
    "Step onto the glowing '>' Cavern Stairs nearby and tap 'Descend' for Floor 2.",
    "Try the bottom Stance bar, then bump a cave beast or tap slot [1] to cast your Technique.",
    "Tap 'Get' to loot an item, then tap 'Inv' to equip, use, or inspect [CURIO] gear & Storage.",
    "Stand on '<', tap 'Ascend', then tap 'Map' for the Overworld (try Atlas & Almanac anytime).",
];

const CH2_STEPS: [&str; 4] = [
    "Right-click Mentor Elder Qingxuan and choose Talk.",
    "Pick up the glowing pill or manual beside Elder Qingxuan ('g'), then open Inventory ('i') or Cult ('v') to mend meridians or study Azure Cloud Sutra.",
    "Stand on the Left Chamber's glowing Spirit Vein and run Chunked Meditation ('m' or Cult 'v' -> 1 Day / Until Bottleneck).",
    "Open Three-Paths Cultivation ('v'), inspect the 14-Meridian Pixel Scroll, and click ★ Attempt Realm Breakthrough.",
];

const CH2_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Mentor Elder Qingxuan with the D-Pad and tap 'Talk'.",
    "Grab the glowing pill or manual beside Elder Qingxuan ('Get'), then tap 'Inv' (or 'Cult') to mend meridians or study Azure Cloud Sutra.",
    "Stand on the Left Chamber's glowing Spirit Vein and tap 'Cult' -> '1 Day' / 'Until Bottleneck'.",
    "Inside 'Cult', inspect the 14-Meridian Pixel Scroll and tap ★ Attempt Realm Breakthrough.",
];

const CH3_STEPS: [&str; 5] = [
    "Right-click Mentor Master Lu and choose Talk.",
    "Harvest Ironwood Timber Logs from the glowing tree (Right-click -> Harvest, trains Logging up to Lv.100).",
    "Stand beside the Sawhorse and open Split-Pane Crafting Studio ('r') to refine Timber Planks (Stage 1).",
    "Stand beside the Joiner Workbench and use Crafting Studio ('r') to pick materials & craft a Furniture Kit (Stage 2).",
    "Approach the Steady Pill Cauldron and brew a pill in Crafting Studio ('r' or 'Shift+N').",
];

const CH3_STEPS_MOBILE: [&str; 5] = [
    "Walk beside Mentor Master Lu with the D-Pad and tap 'Talk'.",
    "Stand beside the glowing Ironwood tree and tap 'Use' (or tap the tree) to Harvest & train Logging (cap 100).",
    "Stand beside the Sawhorse and tap 'Craft' (watch green Workstation pills!) to refine Planks (Stage 1).",
    "Stand beside the Joiner Workbench and tap 'Craft' to pick materials & batch-craft a Furniture Kit (Stage 2).",
    "Approach the Steady Pill Cauldron and tap 'Craft' (or '☰ Menus -> Fabao') to brew a pill.",
];

const CH4_STEPS: [&str; 4] = [
    "Right-click Mentor Geomancer Lin and choose Talk.",
    "Toggle the Live Feng Shui Overlay ('Shift+F') to compare Left Supreme vs Right Baleful.",
    "Enter the Right Chamber & dismantle the clashing Smelting Furnace (Right-click -> Furniture).",
    "Open Architect ('F9') to inspect the Dongfu Estate & Spirit Vein Dashboard (build a floor/window) OR Assemble your Tea Table Kit ('i').",
];

const CH4_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Mentor Geomancer Lin with the D-Pad and tap 'Talk'.",
    "Tap '☰ Menus -> FengShui' to compare Left Supreme vs Right Baleful Feng Shui.",
    "Enter the Right Chamber, stand next to the glowing Furnace, tap 'Use' (or long-press) -> Reclaim / Smash.",
    "Tap '☰ Menus -> Arch' to inspect the Dongfu Estate & Spirit Vein Dashboard OR tap 'Inv' to Assemble your Tea Table Kit.",
];

const CH5_STEPS: [&str; 4] = [
    "Probe or inspect the Veiled Sword-Wanderer (Right-click -> Status, then 'p').",
    "Speak with Envoy Recruiter Su to claim a Sect Trial Invitation Writ (or open Quests 'j').",
    "Step out onto the Continental Overworld map by pressing Tab.",
    "Open the Zoomable World Atlas ('M' / 'Shift+M') to inspect provinces and rumor pins.",
];

const CH5_STEPS_MOBILE: [&str; 4] = [
    "Walk near the Veiled Sword-Wanderer, tap them -> Status, then tap 'Probe Aura'.",
    "Walk beside Envoy Recruiter Su, tap 'Talk' to claim a Sect Trial Writ (or tap 'Quests').",
    "Tap '☰ Menus -> Map' to step out onto the Continental Overworld map.",
    "Tap the top-right Mini-Map (or '☰ Menus -> Atlas') to inspect provinces and rumor pins.",
];

// ================= Track 1 (Ch. 6-10), Track 2 (Ch. 11-15), Track 3 (Ch. 16-18): Zero-Reward Masterclasses =================

const CH6_STEPS: [&str; 4] = [
    "Right-click Merchant Shen beside his Market Stall Counter and choose Talk.",
    "Open the Trade & Haggle Studio on Merchant Shen (or his Stall Counter), roll Haggle, or settle a Batch Cart.",
    "Open Merchant Shen's Supply Chest ('Open Storage') to grab your Storage Ring & Satchel, then open Inventory ('i') -> Split / Auto-Bag or Lock an item.",
    "Step into the East Spirit Garden and sow your Spirit-Herb Seed from Inventory ('i').",
];

const CH6_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Merchant Shen or his Stall Counter with the D-Pad and tap 'Talk'.",
    "Tap 'Open Trade Stall', roll Haggle, or switch to '3. Cart & Haggle' to settle a Batch Cart.",
    "Tap Merchant Shen's Supply Chest -> Open Storage to grab your Storage Ring & Satchel, then tap 'Inv' -> Split / Auto-Bag or Lock an item.",
    "Walk to the East Spirit Garden with the D-Pad and use your Spirit-Herb Seed from 'Inv'.",
];

const CH7_STEPS: [&str; 4] = [
    "Right-click Storyteller Tea-Master Chen and choose Talk.",
    "Open the Jianghu Almanac ('Shift+L') to inspect active Rainstorm effects, 7-day forecast, and Lantern Festival.",
    "Approach the Tea Table or Storyteller Drum Stand (Right-click -> Furniture) to sip tea/wine & eavesdrop rumors or listen to a chapter.",
    "Approach the glowing Sky Lantern Stand in the east courtyard and release a Lantern Festival Sky Lantern.",
];

const CH7_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Storyteller Tea-Master Chen with the D-Pad and tap 'Talk'.",
    "Tap 'Jianghu' -> Jianghu Almanac to inspect the active Rainstorm effects, 7-day forecast, and Lantern Festival.",
    "Walk beside the Tea Table or Storyteller Drum Stand and tap it to sip tea/wine, eavesdrop rumors, or listen to a chapter.",
    "Walk to the glowing Sky Lantern Stand in the east courtyard and tap it to release a Sky Lantern.",
];

const CH8_STEPS: [&str; 4] = [
    "Right-click Sword-Master Qiu and choose Talk, then pick up ('g') and equip the glowing Spirit-Iron Jian ('i').",
    "Switch your Martial Stance using 'H' (or the bottom Stance bar: Fierce, Yield, Swift, Still).",
    "Use Qinggong Cloud-Vault by stepping across the West Timber Fence OR hurl the tavern Tea Table beside the sparring ring.",
    "Strike the Stance Sparring Puppet in combat to build Sword Intent and trigger Martial Choreography.",
];

const CH8_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Sword-Master Qiu with the D-Pad and tap 'Talk', then grab ('Get') and equip the glowing Spirit-Iron Jian in 'Inv'.",
    "Tap the bottom Stance bar (Fierce, Yield, Swift, Still) to change your Martial Stance.",
    "Step across the West Timber Fence with the D-Pad to trigger Qinggong Cloud-Vault OR tap the Tea Table to hurl it.",
    "Bump or strike the Stance Sparring Puppet with the D-Pad to build Sword Intent and choreography.",
];

const CH9_STEPS: [&str; 4] = [
    "Right-click Physician Hua and choose Talk.",
    "Cast Thunder Palm ('1') or Frost Needle ('2') onto the conductive puddle or construct to trigger Elemental Chemistry.",
    "Open Jianghu ('Shift+L') -> Physician & Dianxue ('Shift+P') and perform a Dianxue Acupoint Strike or Self-Moxibustion.",
    "Step into the billowing Steam-Fog cover to test ranged True-Sight line-of-sight obstruction.",
];

const CH9_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Physician Hua with the D-Pad and tap 'Talk'.",
    "Tap Technique slot [1] or [2] onto the puddle or construct to trigger Elemental Chemistry.",
    "Tap 'Jianghu' -> Physician & Dianxue and run an Acupoint Strike or Self-Moxibustion.",
    "Walk into the billowing Steam-Fog cover with the D-Pad to test line-of-sight cover.",
];

const CH10_STEPS: [&str; 4] = [
    "Right-click Mentor Sovereign Wuhen and choose Talk.",
    "Open Three-Paths Cultivation ('v' / 'Shift+B') -> 'Body (Ti Xiu)' tab, train Body Stance ('1 Day'), Feast Beast Meat, or lock 500kg Shackles.",
    "Inside 'Body (Ti Xiu)', run Boiling Blood Bath (or cultivate past 30 Crucible / ★ Body Realm Breakthrough).",
    "Switch to 'Soul & Mind-Sea' inside 'Cult' ('v'), contemplate ('1 Turn' / '1 Day'), or Refine Soul Sense.",
];

const CH10_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Mentor Sovereign Wuhen with the D-Pad and tap 'Talk'.",
    "Tap 'Cult' -> 'Body (Ti Xiu)' tab, train Body Stance ('1 Day'), Feast Beast Meat, or lock 500kg Shackles.",
    "Inside 'Body (Ti Xiu)', tap 'Boiling Blood Bath' or cultivate past 30 Crucible / Body Breakthrough.",
    "Switch to 'Soul & Mind-Sea' inside 'Cult', tap '1 Turn' / '1 Day', or tap 'Refine Soul Sense'.",
];

const CH11_STEPS: [&str; 4] = [
    "Right-click Patriarch Jindan and choose Talk.",
    "Pick up the 3 glowing Nine-Yin Canjuan fragments ('g'), then open Cult ('v') -> Scriptures & Arts to Assemble the manual (or toggle Orthodox/Reversed mode).",
    "Stand on the Left Jade Spirit Vein and enter Biguan Seclusion inside Cult ('v') to consolidate your Foundation peak.",
    "Open Cult ('v') -> Qi & Meridians, review the Nine-Grade Golden Core Crucible grade, and attempt your Golden Core Breakthrough.",
];

const CH11_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Patriarch Jindan with the D-Pad and tap 'Talk'.",
    "Grab the 3 glowing Nine-Yin Canjuan fragments ('Get'), then tap 'Cult' -> Scriptures & Arts to Assemble (or toggle Orthodox/Reversed).",
    "Stand on the Left Jade Spirit Vein and tap 'Cult' -> Biguan Seclusion to consolidate your Foundation peak.",
    "Inside 'Cult' -> Qi & Meridians, check your Nine-Grade Golden Core Crucible grade and tap Breakthrough.",
];

const CH12_STEPS: [&str; 4] = [
    "Right-click Sword-Sage Yan and choose Talk.",
    "Ponder the Sword-Scar Stele OR craft a 5-Layer Dao Art inside Cult ('v') -> Scriptures & Arts (Delivery, Payload, Vows, VFX, Callout).",
    "Open Crafting Studio ('r') / Fabao ('Shift+N') and Forge or Nurture your Benming Natal Fabao (also inspect [CURIO] gear in 'i').",
    "Stand beside the Alchemy Tripod and brew an Emergent 5-Element Elixir ('Steady Flame').",
];

const CH12_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Sword-Sage Yan with the D-Pad and tap 'Talk'.",
    "Tap the Sword-Scar Stele to ponder OR craft a 5-Layer Dao Art inside 'Cult' -> Scriptures & Arts.",
    "Tap 'Craft' (or Natal Fabao tab) to Forge or Nurture your Benming Natal Fabao (and inspect [CURIO] gear in 'Inv').",
    "Walk beside the Alchemy Tripod and brew an Emergent 5-Element Elixir ('Steady Flame').",
];

const CH13_STEPS: [&str; 5] = [
    "Right-click any of the 4 Gate Examiners (Proctor, Overseer, Abbot, or Nine-Knot) -> Talk & start an Entrance Trial (or 35c Sweeper Chores).",
    "Complete your chosen trial's physical courtyard stages on the map (follow the gold objective pulse & Quests 'j').",
    "Talk back to your Examiner and click '★ Report Trial Victory & Swear Gate Oath' for your Sect Induction Ceremony.",
    "Open Sect Hub ('F6') to review your assigned Peak, rank, Merit Hall, Precepts, or Knot Pouch.",
    "Deploy a Formation Array Flag from Keep-Open Inventory ('i') onto the courtyard ground to guard the Mountain Gate.",
];

const CH13_STEPS_MOBILE: [&str; 5] = [
    "Walk beside any of the 4 Gate Examiners with the D-Pad, tap 'Talk', and start an Entrance Trial (or 35c Sweeper Chores).",
    "Complete your chosen trial's physical courtyard stages on the map (follow the gold objective pulse & 'Quests').",
    "Talk back to your Examiner and tap '★ Report Trial Victory & Swear Gate Oath' for your Induction Ceremony.",
    "Tap 'Sect' in the studio bar to review your assigned Peak, rank, Merit Hall, Precepts, or Knot Pouch.",
    "Tap 'Inv' and use a Formation Array Flag to anchor a protective array at the gate.",
];

const CH14_STEPS: [&str; 4] = [
    "Right-click Nine-Knot Elder Qi in the Night Bazaar and choose Talk.",
    "Don your Thousand-Faces Mask ('i'), ask rumors in Dialogue, or use Gaibang Eavesdropping.",
    "Speak with the Veiled Shadow Broker after dusk (Nocturnal Ghost Market) OR step through the Velvet Curtain into the 30x22 Auction Hall.",
    "Use your Sealing Array Banner from Inventory ('i') to lock down spatial/ghostly phasing.",
];

const CH14_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Nine-Knot Elder Qi with the D-Pad and tap 'Talk'.",
    "Equip your Thousand-Faces Mask in 'Inv', ask rumors in Dialogue, or tap Eavesdrop.",
    "Talk to the Veiled Shadow Broker after dusk (Ghost Market) OR tap the Velvet Curtain to enter the 30x22 Auction Hall.",
    "Tap 'Inv' and use your Sealing Array Banner to lock down spatial/ghostly phasing.",
];

const CH15_STEPS: [&str; 4] = [
    "Right-click Junior Steward Mei and choose Talk.",
    "Open Sect Hub ('F6') to review Gate Applicants, inspect for rival spies, and adjust Sect Law Doctrine.",
    "Assign a disciple job, stock your Sect Treasury Coffer, set stipend policy, or dispatch an expedition squad from Sect Hub ('F6').",
    "Open the Jianghu Almanac ('Shift+L') to inspect world chronicles, crises, rumor chains, and the Duel Desk.",
];

const CH15_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Junior Steward Mei with the D-Pad and tap 'Talk'.",
    "Tap 'Sect' to review Gate Applicants, inspect for rival spies, and adjust Sect Law Doctrine.",
    "Inside 'Sect', assign a disciple job, check the Treasury Coffer, set stipends, or dispatch an expedition.",
    "Tap 'Jianghu' -> Jianghu Almanac to inspect world chronicles, crises, rumor chains, and the Duel Desk.",
];

const CH16_STEPS: [&str; 4] = [
    "Right-click Abbot Vajra-Fist as a Rootless Shatter-Void Body God vessel and choose Talk.",
    "Open Cult ('v') -> 'Body (Ti Xiu)' and click ★ Shatter Mortal Ceiling into Unbound Flesh I (Rootless Body-God Limit-Break).",
    "Strike the Sparring Construct with a Zero-Qi Martial Art ('1' Star-Plucking Suplex / '2' Vajra Bell).",
    "Open Imperial Court ('Shift+I') to inspect the 3-Wing Jade Palace, Factional Triangle & Jinyiwei Warrants (or inspect Clan 't').",
];

const CH16_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Abbot Vajra-Fist with the D-Pad and tap 'Talk'.",
    "Tap 'Cult' -> 'Body (Ti Xiu)' and tap ★ Shatter Mortal Ceiling into Unbound Flesh I.",
    "Tap slot [1] or [2] against the Sparring Construct using a Zero-Qi Martial Art.",
    "Tap 'World' -> Imperial Court to inspect the Jade Palace, Factional Triangle & Jinyiwei Warrants (or tap Clan).",
];

const CH17_STEPS: [&str; 4] = [
    "Right-click Beast-Kin Guide Bai and choose Talk.",
    "Open Cult ('v') -> 'Species & Kin' tab to inspect your non-human lineage, disguise veil status, and racial traits.",
    "Trigger a racial ability (e.g. Yao Parley, Huaxing, Automaton Module, Plant Shrine, or Xinmo Host Whisper).",
    "Open Jianghu ('Shift+L') -> Tianji Scrolls to verify how your mask shields your true identity from bounties.",
];

const CH17_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Beast-Kin Guide Bai with the D-Pad and tap 'Talk'.",
    "Tap 'Cult' -> 'Species & Kin' tab to inspect your non-human lineage, disguise veil status, and traits.",
    "Trigger a racial ability (Yao Parley, Huaxing, Automaton Module, Plant Shrine, or Xinmo Whisper).",
    "Tap 'Jianghu' -> Tianji Scrolls to verify how your mask shields your true identity.",
];

const CH18_STEPS: [&str; 4] = [
    "Right-click Astral Herald Lin and choose Talk.",
    "Open Heaven, Court & Diyu ('U') to inspect the 4 Immortal Continents, Mystical Clan Trials, and Cross-World Faith Decrees.",
    "Launch a Clan Bloodline Trial, broadcast a Cross-World Faith Decree, or enter the 36x22 Peach Banquet / Yaochi Heist.",
    "Switch to Diyu (']') to inspect Awakened Past-Life Techniques and descend into the 52x24 Living Diyu Jailbreak.",
];

const CH18_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Astral Herald Lin with the D-Pad and tap 'Talk'.",
    "Tap '☰ Menus -> Heaven' to browse the 4 Immortal Continents, Clan Trials & Cross-World Faith Decrees.",
    "Inside Heaven ('Map | Actions'), start a Clan Trial, cast a Faith Decree, or enter Peach Banquet / Yaochi Heist.",
    "Switch to 'Diyu & Cycle' to view Awakened Past-Life Techniques and enter the 52x24 Living Diyu Jailbreak.",
];

const CH19_STEPS: [&str; 4] = [
    "Right-click Rogue-Captain Han in Shadow Alley and choose Talk.",
    "Case Gilded Merchant Wu's pockets (Right-click -> Crime / Pickpocket) OR sabotage the West Town Alarm Gong.",
    "Stand beside the Bound Bandit Captive in the North-East cell yard, open Nemesis Pyramid ('F8'), and Interrogate, Ransom, or Release them.",
    "Open Party Studio ('F4' / 'Shift+C') to switch a Companion Doctrine, click Share Healing Pills, or transmit Qi via Chuan Gong.",
];

const CH19_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Rogue-Captain Han with the D-Pad and tap 'Talk'.",
    "Walk beside Gilded Merchant Wu -> Crime / Pickpocket (or tap the West Alarm Gong to muffle it).",
    "Stand beside the Bound Bandit Captive, tap 'Jianghu' -> Nemeses, and Interrogate, Ransom, or Release them.",
    "Tap 'Party' ('F4') to switch a Companion Doctrine, tap Share Healing Pills, or transmit Qi via Chuan Gong.",
];

const CH20_STEPS: [&str; 4] = [
    "Right-click Elder Mo of the Forbidden Pavilion and choose Talk.",
    "Grab the Ancestral Spirit Tablet ('g'), then open Clan & Lineage ('t') to Swear a Heart-Demon Oath (try a Loophole Clause), Impart Dao, or Enshrine the Tablet.",
    "Step beside the fallen cultivator corpse in the East Pavilion, open Physician ('Shift+P'), and Harvest a Forbidden Organ, Graft it, or Raise a Corpse Thrall.",
    "Open Jianghu Almanac ('Shift+L') -> Duel Desk to place a Duel Wager / 3-Year Pact / Gate Challenge (or Lure a Runaway Pill in 'Shift+N').",
];

const CH20_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Elder Mo of the Forbidden Pavilion with the D-Pad and tap 'Talk'.",
    "Grab the Ancestral Spirit Tablet ('Get'), then tap 'Jianghu' -> Clan to Swear an Oath, Impart Dao, or Enshrine the Tablet.",
    "Stand beside the fallen cultivator corpse, tap 'Jianghu' -> Physician, and Harvest an Organ, Graft it, or Raise a Thrall.",
    "Tap 'Jianghu' -> Almanac -> Duel Desk to place a Duel Wager / 3-Year Pact (or Lure a Runaway Pill in Fabao).",
];

const CHAPTERS: [TutorialChapterInfo; 20] = [
    TutorialChapterInfo {
        chapter: 1,
        track: 0,
        track_order: 0,
        title: "Ch. 1, Mortal Survival & Tactical Combat",
        difficulty: "Beginner · Sandbox Bridge",
        summary: "Learn movement, Mentor dialogue, meditation, cavern diving, aimed/technique combat, looting, and stepping onto the living Jianghu Overworld. Graduates can keep playing cleanly in the live sandbox!",
        live_example: "Playable Willow Ford village & Floor-2 Cavern with Safe Practice shield enabled by default.",
        can_continue_sandbox: true,
        steps: &CH1_STEPS,
    },
    TutorialChapterInfo {
        chapter: 2,
        track: 0,
        track_order: 1,
        title: "Ch. 2, Qi Cultivation, Meridians & Breakthroughs",
        difficulty: "Core Systems",
        summary: "Use the Three-Paths Cultivation Studio ('v') with its 14-Meridian Pixel Scroll, Chunked Meditation (1t / 1d / 7d / Until Bottleneck), and the Split-Seal Breakthrough Ceremony while seeing how Spirit Veins accelerate Qi.",
        live_example: "Side-by-side Chambers: Left Spirit-Vein Jade Sanctuary (+Qi/Progress surge) vs. Right Barren Stone Room.",
        can_continue_sandbox: false,
        steps: &CH2_STEPS,
    },
    TutorialChapterInfo {
        chapter: 3,
        track: 0,
        track_order: 2,
        title: "Ch. 3, Foraging, Tools, Split-Pane Crafting & Alchemy",
        difficulty: "Economy & Craft",
        summary: "Train Gathering skills (cap Lv.100) and use the Split-Pane Crafting Studio ('r') with live green Workstation badges, wrapped recipes, Five-Element material choices, batch crafting, and Steady Flame alchemy.",
        live_example: "Side-by-side Workshop & Dual Cauldrons: Steady Tripod vs. Ash-scorched Overdrive Explosion Demo.",
        can_continue_sandbox: false,
        steps: &CH3_STEPS,
    },
    TutorialChapterInfo {
        chapter: 4,
        track: 0,
        track_order: 3,
        title: "Ch. 4, Dongfu Building, Architect Mode & Living Feng Shui",
        difficulty: "Estate & Geomancy",
        summary: "Read live Five-Element room Feng Shui with Shift+F, repair a Baleful clash hands-on, and manage your Dongfu Estate, Spirit Vein & Feng Shui Dashboard inside Architect Mode ('F9').",
        live_example: "Side-by-side Chambers: Left Supreme Grotto-Heaven (Jade + Bookshelf) vs. Right Baleful Clash (Furnace + Bath Tub).",
        can_continue_sandbox: false,
        steps: &CH4_STEPS,
    },
    TutorialChapterInfo {
        chapter: 5,
        track: 0,
        track_order: 4,
        title: "Ch. 5, Living Jianghu, Sects, Aura Probe & World Atlas",
        difficulty: "Politics & Exploration",
        summary: "Pierce NPC Aura Fog with Divine Sense Probing (p), check commissions & standing (j), traverse the Continental Overworld (Tab), and inspect trade/terrain overlays on the Atlas (Shift+M).",
        live_example: "Envoy Pavilion with an obscured Wanderer (hidden motives revealed on Probe) + full Continental Atlas access.",
        can_continue_sandbox: false,
        steps: &CH5_STEPS,
    },
    TutorialChapterInfo {
        chapter: 6,
        track: 1,
        track_order: 0,
        title: "Ch. 6, Market Stalls, Split Storage, Rings & Farming",
        difficulty: "Masterclass · Zero-Reward",
        summary: "Master the split-pane Trade & Haggle Studio with net-settled Buy+Sell carts, loot Merchant Shen's Supply Chest into our Split Storage UI with Storage Rings & Herb Satchels, and cultivate a Spirit-Herb garden.",
        live_example: "Market Bazaar Stall counter with Merchant Shen, unlocked Supply Chest, Storage Rings, and East Spirit Garden.",
        can_continue_sandbox: false,
        steps: &CH6_STEPS,
    },
    TutorialChapterInfo {
        chapter: 7,
        track: 1,
        track_order: 1,
        title: "Ch. 7, Weather, Seasons, Festivals & Rainy Inns",
        difficulty: "Living World · Zero-Reward",
        summary: "Read live weather and 7-day forecasts in the Jianghu Almanac ('Shift+L'), feel Rainstorm tile effects, sip tea or listen to a Live Storyteller inside a warm inn, and release a Sky Lantern during the Lantern Festival.",
        live_example: "Rainy Inn & Lantern Festival Courtyard with Storyteller Tea-Master Chen, active Rainstorm, Tea Table, Drum Stand, and Sky Lantern Stand.",
        can_continue_sandbox: false,
        steps: &CH7_STEPS,
    },
    TutorialChapterInfo {
        chapter: 8,
        track: 1,
        track_order: 2,
        title: "Ch. 8, Martial Stances, Qinggong & Flying Swords",
        difficulty: "Martial Craft · Zero-Reward",
        summary: "Swap between the 4 Martial Stances (Fierce, Yield, Swift, Still), vault cleanly across courtyard obstacles with Qinggong Lightness, hurl tavern furniture, and build Sword Intent against a sparring construct.",
        live_example: "Sword-Wind Courtyard with West Timber Fence for Cloud-Vaulting, gleaming floor Spirit-Iron Jian, hurlable Tea Table, and Stance Sparring Puppet.",
        can_continue_sandbox: false,
        steps: &CH8_STEPS,
    },
    TutorialChapterInfo {
        chapter: 9,
        track: 1,
        track_order: 3,
        title: "Ch. 9, Five-Element Resonance, Tile Chemistry & Dianxue",
        difficulty: "Masterclass · Zero-Reward",
        summary: "Test conductive Lightning/Water and Fire/Ice -> Steam-Fog tile chemistry, take cover from ranged locks inside billowing steam, and practice Physician Acupuncture & Dianxue acupoint strikes.",
        live_example: "Dual Elemental Arena with conductive puddles, billowing Steam-Fog cover, sparring construct, and Physician Hua.",
        can_continue_sandbox: false,
        steps: &CH9_STEPS,
    },
    TutorialChapterInfo {
        chapter: 10,
        track: 1,
        track_order: 4,
        title: "Ch. 10, Three-Paths Studio: Ti Xiu, Pure Soul & Xinmo",
        difficulty: "Advanced / Wacky",
        summary: "Master Body Tempering (Ti Xiu) & Pure Soul / Mind-Sea inside the unified Three-Paths Cultivation Studio ('v' / 'Shift+B'), complete with dedicated pixel-art scrolls, chunked training, 500 kg Shackles, Telekinetic Blades, and Xinmo arts.",
        live_example: "Three-Path Sovereign Hall with Ti Xiu crucible hearth, Soul sword rack, and Xinmo ancestral altar.",
        can_continue_sandbox: false,
        steps: &CH10_STEPS,
    },
    TutorialChapterInfo {
        chapter: 11,
        track: 2,
        track_order: 0,
        title: "Ch. 11, Nine-Grade Golden Core, Biguan & Torn Manuals",
        difficulty: "Cultivation Rituals · Zero-Reward",
        summary: "Collect 3 torn Nine-Yin Canjuan fragments to assemble a complete scripture (or test Orthodox vs. Reversed circulation), enter Biguan Seclusion inside a Jade Spirit-Vein sanctuary, and inspect your Nine-Grade Golden Core Crucible grade.",
        live_example: "Nine-Grade Crucible Grotto pre-seeded at Foundation peak beside 3 glowing Canjuan fragments, Jade Spirit Vein, and Crucible Preparation Chest.",
        can_continue_sandbox: false,
        steps: &CH11_STEPS,
    },
    TutorialChapterInfo {
        chapter: 12,
        track: 2,
        track_order: 1,
        title: "Ch. 12, Custom Dao Arts, Natal Fabao & 5-Element Alchemy",
        difficulty: "Masterclass · Zero-Reward",
        summary: "Ponder Sword-Scar Steles to synthesize bespoke Custom Dao Arts, bond & temper your Benming Natal Fabao, and brew emergent Five-Element pills over a live Alchemy Tripod.",
        live_example: "Grandmaster Scripture & Pill Hall with Sword-Scar Stele, Sword-Sage Yan, and Steady Alchemy Tripod.",
        can_continue_sandbox: false,
        steps: &CH12_STEPS,
    },
    TutorialChapterInfo {
        chapter: 13,
        track: 2,
        track_order: 2,
        title: "Ch. 13, Playable Sect Trials, Multi-Peak Sects & Arrays",
        difficulty: "Masterclass · Zero-Reward",
        summary: "Meet Orthodox, Demonic, Golden Bell Monastic, and Nine-Knot Beggar Examiners side by side beside their physical courtyard props, play through a full multi-step Entrance Trial quest, turn it in for Induction, and anchor Gate Arrays.",
        live_example: "Four-Traditions Trial Plaza featuring all 4 badged Examiners, Heart-Mirror, Spirit Pillar, Blood-Pit Initiates, Lotus Basin, Incense Brazier & passersby.",
        can_continue_sandbox: false,
        steps: &CH13_STEPS,
    },
    TutorialChapterInfo {
        chapter: 14,
        track: 2,
        track_order: 3,
        title: "Ch. 14, En-Chou, Face, Tianji Masks, Four Arts & Auctions",
        difficulty: "Masterclass · Zero-Reward",
        summary: "Track En-Chou Life Debts & Blood Feuds, Face (Mianzi), and the Weijunzi hypocrite path in Profile -> Bonds. Play Weiqi & Moonlit Guqin, conceal your karma behind a Thousand-Faces Mask, eavesdrop street rumors, bid in the 30x22 Auction Hall, and anchor Sealing Arrays.",
        live_example: "Shadow Pavilion Night Bazaar with Nine-Knot Elder Qi, Weiqi & Guqin stands, seeded Life Debt, Veiled Shadow Broker, and Auction Velvet Curtain.",
        can_continue_sandbox: false,
        steps: &CH14_STEPS,
    },
    TutorialChapterInfo {
        chapter: 15,
        track: 2,
        track_order: 4,
        title: "Ch. 15, Sect Commander, Gate Spies & Disciples",
        difficulty: "Grandmaster · Zero-Reward",
        summary: "Found and govern a living sect: screen Gate Applicants for planted rival spies, switch Sect Law Doctrines, manage disciple moods, stock the Sect Treasury Coffer, dispatch Overworld expeditions, and track chronicles in the Jianghu Almanac.",
        live_example: "Mountain-Gate Command Courtyard with Junior Steward Mei, disciples, and a founded sect ready for Governance (F6).",
        can_continue_sandbox: false,
        steps: &CH15_STEPS,
    },
    TutorialChapterInfo {
        chapter: 16,
        track: 3,
        track_order: 0,
        title: "Ch. 16, Rootless Body-God Limit-Break & Imperial Court",
        difficulty: "Masterclass · Zero-Reward",
        summary: "Walk the exclusive Rootless (no_root) Body-God ladder past Body Tempering 9th Layer, test Zero-Qi Martial Arts (Star-Plucking Suplex & Vajra Bell), and inspect the 3-Wing Jade Imperial Palace, Court Factional Triangle & Jinyiwei Warrants.",
        live_example: "Sovereign Limit-Break Sanctuary pre-seeded as a Rootless Body Tempering (9th Layer) vessel facing Abbot Vajra-Fist.",
        can_continue_sandbox: false,
        steps: &CH16_STEPS,
    },
    TutorialChapterInfo {
        chapter: 17,
        track: 3,
        track_order: 1,
        title: "Ch. 17, Non-Human Paths, Disguises & Xinmo",
        difficulty: "Grandmaster · Zero-Reward",
        summary: "Walk the Jianghu as a Spirit Beast, Sword Spirit, Yin Ghost, Plant Spirit, Bronze Automaton, or Heart Demon (Xinmo). Manage Huaxing disguises, non-human abilities, and Tianji identity masks.",
        live_example: "Hidden Enclave Sanctuary pre-seeded as a Spirit Beast with Beast-Kin Guide Bai and a Silk Veil ready in your pack.",
        can_continue_sandbox: false,
        steps: &CH17_STEPS,
    },
    TutorialChapterInfo {
        chapter: 18,
        track: 3,
        track_order: 2,
        title: "Ch. 18, Heaven Court, Faith Decrees & Living Diyu",
        difficulty: "Grandmaster · Zero-Reward",
        summary: "Explore the 4 Immortal Continents, Mystical Clan Bloodline Trials, Cross-World Faith Decrees, 36x22 Peach Banquet & Yaochi Vault Heist, Awakened Past-Life Technique Unlocks, and the physical 52x24 Living Diyu Jailbreak.",
        live_example: "Astral Ascension Terrace with Astral Herald Lin, Counterfeit Joss Paper, and Immortal Spirit Jade ready for Upper-Realm trials.",
        can_continue_sandbox: false,
        steps: &CH18_STEPS,
    },
    TutorialChapterInfo {
        chapter: 19,
        track: 3,
        track_order: 3,
        title: "Ch. 19, Crime, Captives & Companions",
        difficulty: "Grandmaster · Zero-Reward",
        summary: "Case pockets, pickpocket or muffle a Town Alarm Gong in Shadow Alley, interrogate or ransom a shackled Captive inside Nemesis Captive Cells ('F8'), and lead Companions in Party Studio ('F4') with Doctrines, Share Healing Pills, and Chuan Gong.",
        live_example: "Shadow Alley & Companion Hearth with Gilded Merchant Wu, West Alarm Gong, Bound Bandit Captive, and companion Swordsman Su.",
        can_continue_sandbox: false,
        steps: &CH19_STEPS,
    },
    TutorialChapterInfo {
        chapter: 20,
        track: 3,
        track_order: 4,
        title: "Ch. 20, Oaths, Forbidden Alchemy, Duels & Legacy",
        difficulty: "Grandmaster · Zero-Reward",
        summary: "Swear Heart-Demon Oaths with loophole clauses, enshrine Ancestral Spirit Tablets ('t'), harvest/graft Forbidden Organs or raise Corpse Thralls ('Shift+P'), and place Duel Pacts & Wagers on the interactive Almanac Duel Desk ('Shift+L').",
        live_example: "Forbidden Pavilion Courtyard with Elder Mo, Ancestral Altar, Disciple Lin, a fallen Golden Core corpse, and a live 3-Year Duel Pact.",
        can_continue_sandbox: false,
        steps: &CH20_STEPS,
    },
];

pub fn tutorial_chapters() -> &'static [TutorialChapterInfo] {
    &CHAPTERS
}

pub fn chapter_info(chapter: u8) -> &'static TutorialChapterInfo {
    let idx = (chapter.clamp(1, 20) - 1) as usize;
    &CHAPTERS[idx]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TutorialChapterView {
    pub chapter: u8,
    pub track: u8,
    pub track_order: u8,
    pub title: &'static str,
    pub difficulty: &'static str,
    pub summary: &'static str,
    pub live_example: &'static str,
    pub can_continue_sandbox: bool,
    pub steps: &'static [&'static str],
}

pub fn steps_for_chapter(chapter: u8, mobile: bool) -> &'static [&'static str] {
    if !mobile {
        return chapter_info(chapter).steps;
    }
    match chapter.clamp(1, 20) {
        1 => &CH1_STEPS_MOBILE,
        2 => &CH2_STEPS_MOBILE,
        3 => &CH3_STEPS_MOBILE,
        4 => &CH4_STEPS_MOBILE,
        5 => &CH5_STEPS_MOBILE,
        6 => &CH6_STEPS_MOBILE,
        7 => &CH7_STEPS_MOBILE,
        8 => &CH8_STEPS_MOBILE,
        9 => &CH9_STEPS_MOBILE,
        10 => &CH10_STEPS_MOBILE,
        11 => &CH11_STEPS_MOBILE,
        12 => &CH12_STEPS_MOBILE,
        13 => &CH13_STEPS_MOBILE,
        14 => &CH14_STEPS_MOBILE,
        15 => &CH15_STEPS_MOBILE,
        16 => &CH16_STEPS_MOBILE,
        17 => &CH17_STEPS_MOBILE,
        18 => &CH18_STEPS_MOBILE,
        19 => &CH19_STEPS_MOBILE,
        _ => &CH20_STEPS_MOBILE,
    }
}

pub fn tutorial_chapters_for(mobile: bool) -> Vec<TutorialChapterView> {
    CHAPTERS
        .iter()
        .map(|c| {
            let summary = if mobile && c.chapter == 4 {
                "Read live Five-Element room Feng Shui with '☰ Menus -> FengShui', identify why Water bathtubs clash next to Fire furnaces, repair a Baleful room hands-on, and build with Architect tools."
            } else if mobile && c.chapter == 5 {
                "Pierce NPC Aura Fog with Divine Sense Probing, check commissions & standing ('Quests'), traverse the Continental Overworld ('Map'), and inspect trade/terrain overlays on the Atlas."
            } else {
                c.summary
            };
            TutorialChapterView {
                chapter: c.chapter,
                track: c.track,
                track_order: c.track_order,
                title: c.title,
                difficulty: c.difficulty,
                summary,
                live_example: c.live_example,
                can_continue_sandbox: c.can_continue_sandbox,
                steps: steps_for_chapter(c.chapter, mobile),
            }
        })
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TutorialWindowGuide {
    pub window_id: String,
    pub tab_id: String,
    pub control_id: String,
    pub callout_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TutorialUiSnapshot {
    pub active: bool,
    pub academy_mode: bool,
    pub chapter: u8,
    pub chapter_title: String,
    pub completed: bool,
    pub can_continue_sandbox: bool,
    pub safe_practice: bool,
    pub step_index: usize,
    pub step_total: usize,
    pub step_title: String,
    pub objective: String,
    pub worked_example: String,
    pub target_tile: Option<(i32, i32)>,
    pub target_tile_label: String,
    pub target_hud_action: String,
    pub window_guide: Option<TutorialWindowGuide>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompendiumEntry {
    pub category: u8,
    pub title: &'static str,
    pub hotkeys: &'static str,
    pub summary: &'static str,
    pub worked_example: &'static str,
    pub keywords: &'static str,
}

const COMPENDIUM_ENTRIES: [CompendiumEntry; 45] = [
    CompendiumEntry {
        category: 0,
        title: "Movement, Bump-Combat & Right-Click Submenus",
        hotkeys: "WASD+QEZC / Arrows / Numpad · Left/Right-Click",
        summary: "Step onto walkable ground or bump into red hostile foes to strike cleanly. Peaceful villagers and Sect elders are never harmed by movement bumps.",
        worked_example: "Right-click any tile, creature, or workstation to open clean expandable submenus ('▸') without clutter.",
        keywords: "move attack bump submenu mouse click walk",
    },
    CompendiumEntry {
        category: 0,
        title: "Look Mode, Auto-Explore & Targeted Techniques",
        hotkeys: "x · o · 1-9 · Tab · p",
        summary: "Press 'x' to inspect any visible or remembered tile, 'o' to auto-explore safely, and '1-9' to ready a Qi technique (Tab cycles valid enemy targets).",
        worked_example: "Cast Sword Qi [2] from 3+ tiles away before closing into melee, and configure Auto-Collect loot rules with 'p'.",
        keywords: "look inspect explore technique aim range auto collect",
    },
    CompendiumEntry {
        category: 1,
        title: "Mortal Survival, Limbs & Unforgiving Encounters",
        hotkeys: "g · i · f · m",
        summary: "Combat injuries can maim arms, legs, or meridians. Carry healing pills, whetstones, and meridian balm, and climb '<' upstairs whenever outmatched.",
        worked_example: "Right-click an enemy -> Combat maneuvers to aim strikes at limbs or Dantian; press 'f' -> Wounds & Body to inspect injuries.",
        keywords: "survival wounds limbs severed heal balm retreat stairs",
    },
    CompendiumEntry {
        category: 1,
        title: "Meditation, Qi Recovery & Overworld Transitions",
        hotkeys: "m · > · < · Tab",
        summary: "Press 'm' in safe ground to regenerate HP/Qi and advance cultivation insight. Stand on '>' staircases to enter caverns, or press 'Tab' for the Continental Overworld.",
        worked_example: "Finish Willow Ford Ch. 1 (6/6) and click 'Continue in Full World' to keep your gear, Elder rapport, and Spirit Stone reward.",
        keywords: "meditate stairs cavern dungeon overworld tab transition",
    },
    CompendiumEntry {
        category: 2,
        title: "Cultivation Realms, Spirit Roots & Breathing Manuals",
        hotkeys: "v · i · f",
        summary: "Your manual's element and Spirit Root purity scale every meditation turn. Low-tier manuals cap breakthrough ceiling until you study a superior jade-slip scripture.",
        worked_example: "Ch. 2 Left vs Right Grotto: Meditating on a Spirit Vein inside Jade flooring multiplies Qi gain vs barren cavern rock.",
        keywords: "cultivation realm spirit root manual breathing sutra progress",
    },
    CompendiumEntry {
        category: 2,
        title: "Internal Meridians & Foundation+ Bottlenecks",
        hotkeys: "f · v · i",
        summary: "Eight Extra & Twelve Primary Meridians govern Qi throughput. Damaged meridians throttle meditation and bottleneck stability until mended by pills or rest.",
        worked_example: "Eat a Meridian-Mending Pill from Inventory ('i') before pressing 'v' -> Attempt Breakthrough at bottleneck.",
        keywords: "meridian blockage injured mend pill bottleneck foundation golden core",
    },
    CompendiumEntry {
        category: 2,
        title: "Heavenly Tribulations, Karma & Lightning Surfing",
        hotkeys: "v · ]",
        summary: "Core Formation and higher breakthroughs summon multi-wave Sky Thunder plus Heart-Demon manifestations. Virtuous Merit shields strikes; Scarlet Karma draws fiercer bolts.",
        worked_example: "Equip Lightning-Ward Jades before tribulation, or kite hostile enemies beneath incoming lightning arcs for Trespasser Wrath!",
        keywords: "tribulation lightning karma ward jade heart demon wave",
    },
    CompendiumEntry {
        category: 3,
        title: "Clustered Foraging & Harvesting Tools",
        hotkeys: "Right-click Resource Node · Skill: Foraging/Mining",
        summary: "Every province grows clustered bamboo groves, ironwood trees, mulberry silk cocoons, herb patches, and cave ore seams. Bare hands gather basics; Axes, Pickaxes & Sickles double yield.",
        worked_example: "Ch. 3 West Yard: Harvest Ironwood Timber Tree -> yields raw logs tagged with 'ironwood' material lineage.",
        keywords: "harvest forage tree ore vein bamboo herb axe pickaxe sickle",
    },
    CompendiumEntry {
        category: 3,
        title: "Two-Stage Crafting & Material Inheritance",
        hotkeys: "r · Workstations",
        summary: "Stage 1 refines raw wood/stone/ore/silk into Planks, Cut Blocks, Ingots, or Cloth Bolts at workstations. Stage 2 forges weapons or Furniture Kits that inherit hardness, color tint & Five-Element aura.",
        worked_example: "Ch. 3 Chain: Raw Ironwood Log -> Sawhorse Plank -> Joiner Workbench Carved Bed Kit -> Star-Iron Ingot -> Hundred-Forging Sword.",
        keywords: "craft plank ingot kit workstation anvil sawhorse material inherit",
    },
    CompendiumEntry {
        category: 3,
        title: "Cauldron Alchemy, Flame Control & Pill Toxicity",
        hotkeys: "Shift+N · r · Pill Cauldron",
        summary: "Gentle Simmer & Steady Flame brew reliable pills; Fierce Yang Fire pushes potent elixirs; Heavenly Overdrive risks shattering chamber walls into Hallucinogenic Slag!",
        worked_example: "Ch. 3 East Hall compares the intact Steady Tripod beside an ash-rimmed Overdrive blast site. Repeated pills build Pill Toxicity.",
        keywords: "alchemy cauldron flame heat overdrive explosion pill toxicity",
    },
    CompendiumEntry {
        category: 4,
        title: "Living Five-Element Feng Shui Geomancy",
        hotkeys: "Shift+F",
        summary: "Five-Element generating pairs (Wood->Fire->Earth->Metal->Water) uplift a room toward Supreme Grotto-Heaven (+45% meditation, passive healing). Overcoming pairs (Fire<>Metal, Water<>Fire) sour it to Baleful Yin Lair.",
        worked_example: "Ch. 4 Comparison: Left Jade Scripture Chamber boosts cultivation; Right Furnace + Cedar Bath creates a Water/Fire clash that slowly harms occupants.",
        keywords: "feng shui overlay element harmony clash baleful supreme grotto",
    },
    CompendiumEntry {
        category: 4,
        title: "Architect Mode, Furniture Kits & Dongfu Jurisdiction",
        hotkeys: "F9 · i · Right-click Furniture",
        summary: "Lay Timber/Flagstone/Jade floors, bridge rivers, raise Lattice Windows (letting you see cleanly through walls), and assemble packed Furniture Kits. Mind faction patrols unless you hold a Land Deed or Illusion Veil.",
        worked_example: "Use Town Steward Tickets cleanly in settlements, or sneak into Trapdoor Basements after tapping flagstones to search secrets.",
        keywords: "architect dongfu build window bridge deed trapdoor basement furniture kit",
    },
    CompendiumEntry {
        category: 5,
        title: "Aura Fog, Divine Sense Probing & Social Masks",
        hotkeys: "p (in Profile) · f · Right-click NPC",
        summary: "NPC cultivation realms, inner personality traits, and secret motives are hidden behind Aura Fog until trust grows or you extend Divine Sense to Probe ('p').",
        worked_example: "Ch. 5 Courtyard: Probe Veiled Sword-Wanderer from safe sight to pierce their concealed social mask (watch for angry backlash against Elders!).",
        keywords: "probe aura fog divine sense social mask personality trust inspect",
    },
    CompendiumEntry {
        category: 5,
        title: "Four-Stream Quests, Nemesis Feuds & Sect Careers",
        hotkeys: "j · F6 · F8",
        summary: "Track Sect Tasks, Town Bounties, Personal Vows & World Calls with 'j', manage Sect Peaks & disciples with 'F6', and track scarred returning Nemeses on the Hierarchy Board ('F8').",
        worked_example: "Rising reputation tiers unlock 10-25% merchant discounts and Honorary Elder Council seats.",
        keywords: "quest reputation sect colony nemesis faction hierarchy",
    },
    CompendiumEntry {
        category: 5,
        title: "Continental Overworld & Zoomable World Atlas",
        hotkeys: "Tab · M · Backspace · Walk Map Border",
        summary: "Walk off any local border tile or press Tab to hike across provinces with Natural Geodesic Faction Borders, 24 Regional Minor Factions, and a 3-Tier Fog-of-Intel World Atlas (M). Read Town Directory Signposts and press Backspace to auto-walk to spotted elders, shops, boards, and stairs.",
        worked_example: "Switch World Atlas tabs between Terrain, Faction Territory, Spirit-Vein Heatmap, and Discovered Landmarks; use Informants or Divination to uncover rumor rings.",
        keywords: "overworld atlas map province skiff teleport array travel poi finder signpost rumor",
    },
    CompendiumEntry {
        category: 6,
        title: "Rootless Body-Tempering Ascension (Ti Xiu)",
        hotkeys: "Cult ('v' -> Body tab) · Shift+B",
        summary: "Cultivators with 0 Spirit Root, or shattered Dantians, forge 5 anatomical regions and 9 Ti Xiu Body Realms via Wild and Dongfu Crucibles (Magma, Frost, Gravity), Overdrive bursts, Yao-King Dharma Totems, Beast-Meat Feasts, and 500 kg Shackles.",
        worked_example: "Wear 500 kg Shackles in combat or stance drills for bonus Crucible progress, temper at a Nine-Earth Gravity Stele, then breach the 9-Wave Golden Celestial Gate.",
        keywords: "ti xiu body tempering shackles yao blood meat feast crucible overdrive totem",
    },
    CompendiumEntry {
        category: 6,
        title: "Pure Soul Sovereign & Telekinetic Blade Arrays",
        hotkeys: "Cult ('v' -> Soul tab) · Shift+B",
        summary: "Develop Soul-Force in the Soul & Mind-Sea scroll: Three Soul-Severings (San Zhan), WangQing vs YouQing vows, autonomous Fenshen clone revival, out-of-body Yin-Soul roaming, Mirror Lotus Decoys, and orbiting bound Spirit-Blades.",
        worked_example: "Sever your third attachment to anchor a physical Fenshen clone that intercepts fatal blows, then face the 9-Wave Golden Celestial Gate.",
        keywords: "pure soul telekinetic sword array astral projection illusion domain severing san zhan fenshen",
    },
    CompendiumEntry {
        category: 6,
        title: "Playable Non-Human Species & Heart Demon (Xinmo)",
        hotkeys: "Shift+B · Character Creation",
        summary: "Live as a Spirit Beast (Huaxing disguise), Sword Spirit (devour metals, bond Wielder), Yin Ghost (phase 1-tile walls), Plant Spirit (root growth), Bronze Automaton (4-6 arms), or Mind-Sea Xinmo.",
        worked_example: "Undisguised non-humans alarm orthodox towns unless veiled by Bamboo Hats, Silk Veils, Huaxing forms, or a human companion.",
        keywords: "species yao beast sword spirit ghost jiangshi plant automaton xinmo heart demon veil",
    },
    CompendiumEntry {
        category: 3,
        title: "Sword-Scar Steles, Custom Dao Arts & Natal Fabao",
        hotkeys: "Shift+N · v · Right-click Stele",
        summary: "Reach Foundation/Core Formation to found original Martial Strikes or Cultivation Scriptures, and nurture a Benming Natal Fabao inside your Dantian that evolves through 9 tiers.",
        worked_example: "Quench equipped blades in Spirit-Spring water or captured Tribulation Lightning to etch permanent ItemHistory provenance.",
        keywords: "custom dao art natal fabao benming quench stele inscription",
    },
    CompendiumEntry {
        category: 4,
        title: "Booby-Trapped Chests, Concealed Basements & Baths",
        hotkeys: "Right-click Chest/Trapdoor/Tub",
        summary: "Town and ruin chests may hide Poison-Needle or Thunder traps (disarm before opening!). Tap flagstones to uncover concealed basement trapdoors, and soak in Hot Springs to clear grime & trauma.",
        worked_example: "Soaking in a Hot Spring or Cedar Bath restores Hygiene, calms Heart-Demon pressure, and buffs cultivation clarity.",
        keywords: "chest trap disarm trapdoor cellar basement bathhouse hot spring hygiene",
    },
    CompendiumEntry {
        category: 2,
        title: "Bloodline Succession, Clan Lineage & History Weaver",
        hotkeys: "t · F7 · Character Creation",
        summary: "Check heirs, ancestral Spirit Tablets, and family heirlooms with 't'. Inspect 150-1,000 year simulated continental wars, fallen sect ruins, and relic lineages in Legends ('F7').",
        worked_example: "Fallen sects recorded in World History spawn physical multi-floor ruins holding their Patriarch's final relic.",
        keywords: "family clan heir succession ancestor tablet chronicle legends history",
    },
    CompendiumEntry {
        category: 1,
        title: "Five-Phase Tile Chemistry & River Swimming Hazards",
        hotkeys: "Shift+P · Bridges · Skiff",
        summary: "Lightning arcs through puddles and blood; Ice cools Fire into Steam Fog (blocking ranged sight). Entering deep river rapids without Sword-Flight or a Spirit-Skiff risks current sweeps or drowning.",
        worked_example: "Lay a wooden Bridge across canals with Architect Mode (F9) before crossing heavily laden caravans.",
        keywords: "chemistry water lightning steam fog swim drown bridge river",
    },
    CompendiumEntry {
        category: 5,
        title: "Imperial Court, Heavenly Court & Ten-Hall Diyu",
        hotkeys: "U · ] · Shift+I",
        summary: "Climb Mortal Empire ranks (Shift+I) or open the Pixel-Map Heaven, Empyrean Court & Diyu Studio (U / ]) to explore full-scale Immortal Continents, 16 Mystical Bloodline Clans, 2-Stage Celestial Exams, Censorate dossiers, Fengshen appointments, Faith Shrines (Xianghuo), Avatar vs True-Body Descent, and Yaochi/Lingxiao Raids.",
        worked_example: "Time flows 12x to 60x faster in the Mortal Realm below while you walk the four Immortal planes or raid the Yaochi Peach Orchard.",
        keywords: "empire throne longqi heavenly court empyrean censorate diyu celestial yaochi lingxiao fengshen xianghuo",
    },
    CompendiumEntry {
        category: 0,
        title: "Settings, Performance Presets & Save Backups",
        hotkeys: "Cfg · F2 / F3 · Export/Import JSON",
        summary: "Open the 6-tab Settings Studio for Ultra/Balanced/Smooth performance presets, FPS Cap/VSync/FPS Counter, 7 granular map-effect toggles, live 0-100% audio sliders (Master/Music/SFX/Ambience + Mute on Unfocus), and Mod Manager diagnostics. Press F2 to quicksave cleanly or export/import Save JSON backups anytime.",
        worked_example: "On lower-power devices, pick the Smooth preset in Display & Perf to disable idle water/mote redraws while keeping crisp combat readability.",
        keywords: "save backup json settings performance preset fps vsync audio volume slider mod manager safe practice vi keys",
    },
    CompendiumEntry {
        category: 3,
        title: "5-Layer Dao Forge & Procedural Curios",
        hotkeys: "v (Scriptures & Arts) · i (Inventory)",
        summary: "Shape custom Dao Arts across 5 layers: Delivery, Payload, Vows, VFX motif, and Callout. Rare dungeon altars and black-market auction lots also roll Procedural [CURIO] gear pairing a Qud-style power with a quirk or drawback.",
        worked_example: "Inspect any [CURIO] item inside Inventory ('i') or Trade to read its power, drawback, and origin before equipping.",
        keywords: "dao forge 5 layer custom art delivery payload vow vfx curio procedural relic quirk drawback",
    },
    CompendiumEntry {
        category: 2,
        title: "Jianghu Almanac, Rumor Chains & Duel Desk",
        hotkeys: "Shift+L (Almanac tab)",
        summary: "The Jianghu Almanac tracks the current season, 7-day weather forecast, Imperial Decrees, active World Crises, multi-stage Rumor Chains, faction taboos, active Secret Realm laws, Jianghu Standing, and the interactive Duel Desk for Honor Duels, 3-Year Duel Pacts, wagers, and impostors.",
        worked_example: "Click 'Pin on Atlas' beside any geolocated crisis or rumor chain to spotlight its exact coordinates with a gold crosshair, or place a teahouse wager at the Duel Desk.",
        keywords: "almanac journal weather forecast rumor chain world crisis secret realm profile taboo debt duel desk",
    },
    CompendiumEntry {
        category: 2,
        title: "Organic World Events & Highway Checkpoints",
        hotkeys: "Road Travel · Town Strolls · Teahouses",
        summary: "Parametric storylets across 10 event families (fated Qiyu, sect spies, yamen bailiffs, beggars, haunted inns) fire naturally during travel and town strolls. Provincial border checkpoints pop up live with Pass, Bribe, Flash Seal, or Break Through choices.",
        worked_example: "Auto-Travel pauses cleanly during an encounter popup and lets you resume once resolved; silver and gold automatically cover copper tolls.",
        keywords: "organic world event procedural storylet qiyu checkpoint border bribe pass seal road",
    },
    CompendiumEntry {
        category: 4,
        title: "Grand Velvet Auction Hall & Nocturnal Ghost Market",
        hotkeys: "Market Town Velvet Curtain · Shadow Broker (Night)",
        summary: "Step inside the physical 30x22 Grand Velvet Auction Hall to bid live alongside rivals and Nemeses (20% garnishment applies if you owe estate debt). After dusk, talk to a Shadow Broker for Ghost Market wares and weird lifespan/shadow barters.",
        worked_example: "Wait until TimeOfDay::Night before approaching a Shadow Broker to unlock Porcelain Fox Masks, Gu Jars, and Shadow Mortgages.",
        keywords: "auction hall velvet curtain ghost market night shadow broker barter estate debt gu pit",
    },
    CompendiumEntry {
        category: 5,
        title: "Sect Commander, Gate Spies & Disciple Embodiment",
        hotkeys: "F6 (Sect Hub)",
        summary: "Screen Gate Applicants with deterministic spy rolls, switch unified Sect Law Doctrines, tune disciple stipends and moods, dispatch Overworld expeditions, respond to Mountain-Gate siege alerts, and temporarily embody disciples.",
        worked_example: "Generous stipends, mentor pairings, and high Feng Shui can even convince an undercover rival spy to defect to your sect.",
        keywords: "sect commander gate spy applicant doctrine stipend expedition embody siege",
    },
    CompendiumEntry {
        category: 5,
        title: "Living 52x24 Diyu Jailbreak, Meng Po & Six-Paths",
        hotkeys: "] (Diyu Studio) · Enter Living 52x24 Diyu",
        summary: "Descend alive into the physical 52x24 Ten-Hall Diyu map using Yin-Ghost nature, Soul Stage 1+, Counterfeit Joss Paper, or Soul-Cleansing Incense. Interact with the Jasper Heart-Mirror, Book of Life Pedestal, Meng Po's Cauldron, and Six-Paths Wheel.",
        worked_example: "Bottle Meng Po Soup to splash amnesia onto rivals, or choose Spilled-Sleeve Reincarnation to keep memories intact.",
        keywords: "diyu jailbreak meng po cauldron six paths wheel book of life joss paper reincarnation",
    },
    CompendiumEntry {
        category: 2,
        title: "Weather, Seasons & 7-Day Forecast",
        hotkeys: "Shift+L (Almanac) · Map Top-Right Badge",
        summary: "Six live weather states (Clear, Rainstorm, Thunderstorm, Blizzard, Sandstorm, Spirit-Tide Mist) shift across 30-day seasons, affecting tile wetness, Water/Lightning/Frost resonance, visibility, rare fishing, and Qi meditation speed.",
        worked_example: "Try Ch. 7 to watch a live Rainstorm and inspect the 7-day forecast inside Jianghu Almanac ('Shift+L').",
        keywords: "weather season rainstorm thunderstorm blizzard sandstorm spirit mist forecast almanac",
    },
    CompendiumEntry {
        category: 2,
        title: "Nine-Grade Golden Core (Jindan) & Biguan Seclusion",
        hotkeys: "v (Cult -> Qi & Meridians / Biguan)",
        summary: "Golden Core quality (Grade 9 down to Grade 1, plus Grade 0 Heaven-Defying Dao Core) depends on Spirit Vein density, Feng Shui harmony, clean meridians, serenity, weather/season bonus, and Lightning Gamble risk. Enter Biguan Seclusion (30-1080 days) to advance the world and draw epiphanies.",
        worked_example: "Try Ch. 11 on the Jade Spirit Vein, run Biguan Seclusion, and inspect your Crucible factor breakdown before breaking through.",
        keywords: "golden core jindan nine grade crucible biguan seclusion retemper lightning gamble",
    },
    CompendiumEntry {
        category: 2,
        title: "Torn Manuals (Canjuan) & Orthodox vs. Reversed Mode",
        hotkeys: "v (Cult -> Scriptures & Arts)",
        summary: "Collect Upper, Middle, and Lower fragments of legendary classics (Nine-Yin True Sutra, Solitary Nine Swords, Northern-Sea Void Art, Taiji Cloud-Hand Classic) to assemble complete manuals, or risk Deducing early. Completed scriptures unlock Orthodox vs. Reversed circulation.",
        worked_example: "Try Ch. 11 to gather all 3 Nine-Yin fragments from the floor and assemble them inside Cult -> Scriptures & Arts.",
        keywords: "torn manual canjuan fragment assemble deduce orthodox reversed deviation nine yin",
    },
    CompendiumEntry {
        category: 1,
        title: "Martial Stances, Qinggong Vaulting & Flying Swords",
        hotkeys: "H (Cycle Stance) · Bottom Stance Bar",
        summary: "Switch between Fierce, Yield, Swift, and Still stances to shape counters, momentum, and burst openings. Cloud-Vault across fences, windows, and cliff edges with Qinggong Lightness, build Weapon Intent Tiers, and trigger Orbiting Flying Swords and Ink Finishers.",
        worked_example: "Try Ch. 8 to swap stances, vault the West Timber Fence, and duel the Stance Sparring Puppet.",
        keywords: "martial stance fierce yield swift still qinggong cloud vault flying sword intent ink finisher",
    },
    CompendiumEntry {
        category: 4,
        title: "Rainy Teahouses, Live Storytellers & Tavern Brawls",
        hotkeys: "Right-click Tea Table / Storyteller Drum Stand",
        summary: "Sip Longjing Tea, Bamboo Leaf Green, or Scorching Sorghum inside inns to gain temporary XP/Qi/ATK buffs and overhear rumors. Tip Storytellers to hear live chronicles, praise yourself, smear rivals, or hurl tavern stools and lanterns in brawls.",
        worked_example: "Try Ch. 7 to sip tea, listen to Storyteller Chen, and release a Festival Sky Lantern.",
        keywords: "teahouse inn wine tea storyteller eavesdrop rumor tavern brawl hurl furniture",
    },
    CompendiumEntry {
        category: 5,
        title: "En-Chou (Life Debts & Feuds), Face (Mianzi) & Weijunzi",
        hotkeys: "f (Profile -> Bonds)",
        summary: "Spare foes to bind Life Debts (En), or earn maturing Blood Feuds (Chou) when killing clan members. Maintain Face (Mianzi) to settle minor slights with a glare, or walk the hypocritical Weijunzi path while hiding incriminating evidence.",
        worked_example: "Open Ch. 14 and check Profile ('f') -> Bonds to review your seeded Life Debt, Face tier, and Secret Karma.",
        keywords: "en chou life debt blood feud face mianzi weijunzi hypocrite evidence bonds",
    },
    CompendiumEntry {
        category: 5,
        title: "Grand Wulin Dahui, Four Arts & Inheritance Caves",
        hotkeys: "Weiqi Board · Guqin Stand · Jianghu Almanac",
        summary: "Compete at the Grand Wulin Dahui banquet, Dao debate, and Cloud Duel for Five Greats titles. Play Weiqi and Moonlit Guqin duets, carve cliffside poems, meet Hidden Sweeper Monks, and leave Inheritance Caves for future generations.",
        worked_example: "Try Ch. 14's Weiqi Stone Board and Guqin Stand right beside Nine-Knot Elder Qi.",
        keywords: "wulin dahui five greats four arts weiqi guqin cliff poem sweeper monk inheritance cave",
    },
    CompendiumEntry {
        category: 3,
        title: "Unified Split Storage: Chests, Rings & Pouches",
        hotkeys: "i (Inventory -> Split) · Right-click Chest -> Open Storage",
        summary: "Open any world chest, cabinet, or vault via Open Storage to browse and transfer side-by-side against your loose pack OR directly into carried Storage Rings & Specialty Pouches. Use Deposit Matching, Take All, Coin controls, and Item Locks.",
        worked_example: "Try Ch. 6 to loot Merchant Shen's Supply Chest directly into your Cosmos Storage Ring or Herb Satchel.",
        keywords: "split storage chest cabinet vault storage ring pouch satchel deposit matching take all",
    },
    CompendiumEntry {
        category: 5,
        title: "Companions, Party Doctrines & Chuan Gong",
        hotkeys: "F4 / Shift+C (Party Studio)",
        summary: "Recruit up to 4 companions (scaled by Presence, Sect Rank, and Realm). Tactical Doctrines sync straight into each companion's Martial Stance, agile allies Qinggong-vault obstacles, Share Healing Pills keeps a 2-pill player reserve, and Chuan Gong transmits Qi for XP and loyalty.",
        worked_example: "Try Ch. 19 to lead Swordsman Su in Party Studio, toggle Doctrines, and share healing pills cleanly.",
        keywords: "companion party studio f4 doctrine share healing pills chuan gong qi transmission",
    },
    CompendiumEntry {
        category: 5,
        title: "Crime, Pickpocketing, Alarm Gongs & Town Brigs",
        hotkeys: "Right-click NPC -> Crime · Right-click Alarm Gong",
        summary: "Case NPC pockets to weigh Breath Stealth, Pickpocketing, night/weather, and witness odds before lifting purses or planting stolen contraband (Hot-Potato Framing). Muffle Town Alarm Gongs before heists; caught thieves face 4-stage alerts, constables, bribes, or Brig jailbreaks.",
        worked_example: "Try Ch. 19 in Shadow Alley to case Gilded Merchant Wu's sleeves or wedge damp silk into the West Alarm Gong.",
        keywords: "crime pickpocket stealth case pockets reverse pickpocket framing alarm gong muffle constable brig arrest",
    },
    CompendiumEntry {
        category: 5,
        title: "Captives, Shackling, Interrogation & Ransom",
        hotkeys: "F8 (Nemesis Pyramid -> Captive Cells)",
        summary: "Subdue weakened enemies and clamp meridian-sealing shackles onto them. Adjacent captives appear inside the Nemesis Pyramid Captive Cells where you can Interrogate for secrets, Ransom to their clan, Indoctrinate into loyalty, or Release in mercy for reputation and Karma.",
        worked_example: "Try Ch. 19 beside the Bound Bandit Captive to open F8 Captive Cells and test interrogation, ransom, or mercy release.",
        keywords: "captive shackle prisoner interrogation ransom indoctrinate release nemesis cells f8",
    },
    CompendiumEntry {
        category: 5,
        title: "Heart-Demon Oaths, Personal Disciples & Spirit Tablets",
        hotkeys: "t (Clan & Lineage Studio)",
        summary: "Swear binding Heart-Demon Oaths with standard vows or clever loophole clauses (breaking a vow triggers severe tribulation backlash). Mentor Personal Disciples via Impart Dao, and enshrine Ancestral Spirit Tablets to offer incense for lineage blessings.",
        worked_example: "Try Ch. 20 to swear a loophole oath with Disciple Lin and enshrine an Ancestral Spirit Tablet inside Clan ('t').",
        keywords: "heart demon oath loophole clause personal disciple impart dao ancestral spirit tablet incense clan",
    },
    CompendiumEntry {
        category: 6,
        title: "Forbidden Organ Alchemy, Chimera Roots & Corpse Thralls",
        hotkeys: "Shift+P (Physician & Dianxue Studio)",
        summary: "Harvest Spirit Roots, Bloodlines, Golden Cores, or Nascent Souls from fallen foes or captives, inspect meridian graft rejection risk and stolen-qi Aura Veil provenance before grafting Chimera roots, or nail cinnabar seals to raise obedient Corpse Thralls.",
        worked_example: "Try Ch. 20 beside the fallen Golden Core corpse in the East Pavilion and open Physician ('Shift+P') to dissect or raise a thrall.",
        keywords: "forbidden organ alchemy harvest graft chimera root corpse thrall puppet physician dissection",
    },
    CompendiumEntry {
        category: 1,
        title: "Honor Duels, 3-Year Duel Pacts, Qi Mishaps & Runaway Pills",
        hotkeys: "Shift+L (Almanac Duel Desk) · Shift+N (Fabao) · HUD Badges",
        summary: "Challenge Mountain-Gate rungs, fulfill 3-Year Duel Pacts, wager on fights (or throw masked dives at 4:1 odds), and expose impostors at the Almanac Duel Desk. Click pulsing HUD badges when Qi Mishaps (Reversed Meridians +35% power / Leaky Sword-Qi) fire, and cast Spirit-Scent Lure (15 Qi) in Shift+N to catch fleeing Sentient Pills.",
        worked_example: "Try Ch. 20 to place a live Duel Wager on the Almanac Duel Desk before the rival arrives.",
        keywords: "honor duel three year pact wager impostor qi mishap reversed meridians leaky sword runaway sentient pill lure",
    },
    CompendiumEntry {
        category: 6,
        title: "Cross-World Faith Decrees & Awakened Past-Life Techniques",
        hotkeys: "U (Heaven Court) · ] (Diyu & Six-Paths)",
        summary: "Spend 30 Xianghuo Faith inside Heaven Court ('U') to broadcast Cross-World Faith Decrees (Harvest Blessing, Spirit-Tide Surge, Wrathful Tribulation, or Ancestral Fortune) down into lower worlds. Reincarnating through Diyu (']') unlocks permanent past-life techniques at 25%, 50%, 75%, and 100% memory.",
        worked_example: "Try Ch. 18 to inspect both Cross-World Faith Decrees in Heaven ('U') and Awakened Past-Life Techniques in Diyu (']').",
        keywords: "cross world faith decree xianghuo awakened past life technique reincarnation memory heaven diyu",
    },
];

pub fn query_dao_compendium(category: i32, query: &str) -> Vec<&'static CompendiumEntry> {
    let q = query.trim().to_ascii_lowercase();
    COMPENDIUM_ENTRIES
        .iter()
        .filter(|e| {
            let cat_ok = category <= 0 || i32::from(e.category) == category;
            if !cat_ok {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            e.title.to_ascii_lowercase().contains(&q)
                || e.hotkeys.to_ascii_lowercase().contains(&q)
                || e.summary.to_ascii_lowercase().contains(&q)
                || e.worked_example.to_ascii_lowercase().contains(&q)
                || e.keywords.to_ascii_lowercase().contains(&q)
        })
        .collect()
}

fn step_count_for_chapter(ch: u8) -> usize {
    chapter_info(ch).steps.len()
}

fn all_mask_for_chapter(ch: u8) -> u8 {
    let n = step_count_for_chapter(ch) as u32;
    ((1u32 << n) - 1) as u8
}

fn jit_tip_by_id(id: &str) -> Option<JitDaoTipView> {
    JIT_TIPS.iter().find(|t| t.id == id).cloned()
}

/// Evaluate and return at most one unshown Just-in-Time Smart Dao Tip during normal non-academy play.
pub fn evaluate_jit_tip(world: &mut World) -> Option<JitDaoTipView> {
    let (skip, active_id, shown) = {
        let tut = world.get_resource::<TutorialState>()?;
        (
            tut.active && !tut.completed && tut.academy_mode,
            tut.active_jit_tip_id.clone(),
            tut.shown_jit_tips.clone(),
        )
    };
    if skip {
        return None;
    }
    if let Some(aid) = active_id.as_deref()
        && !shown.contains(aid)
        && let Some(view) = jit_tip_by_id(aid)
    {
        return Some(view);
    }

    let player = world
        .query_filtered::<Entity, With<DirectPlayerControl>>()
        .iter(world)
        .next()?;

    let mut matched: Option<&'static str> = None;

    if !shown.contains("heart_demon_high")
        && world.get::<Cultivation>(player).is_some_and(|c| c.heart_demon >= 50)
    {
        matched = Some("heart_demon_high");
    }
    if matched.is_none()
        && !shown.contains("first_curio")
    {
        let has_curio = world.get::<Inventory>(player).is_some_and(|inv| {
            inv.items.iter().any(|&it| {
                world.get::<ItemInstance>(it).is_some_and(|inst| inst.curio.is_some())
            })
        }) || world.get::<Body>(player).is_some_and(|b| {
            b.equipped().any(|it| {
                world.get::<ItemInstance>(it).is_some_and(|inst| inst.curio.is_some())
            })
        });
        if has_curio {
            matched = Some("first_curio");
        }
    }
    if matched.is_none()
        && !shown.contains("ascension_or_diyu")
        && (world.get_resource::<crate::immortal::ImmortalState>().is_some_and(|im| im.ascended)
            || world
                .get_resource::<crate::diyu_celestial::CelestialDiyuState>()
                .is_some_and(|cd| cd.in_diyu_yellow_springs))
    {
        matched = Some("ascension_or_diyu");
    }
    if matched.is_none()
        && !shown.contains("secret_realm")
        && world.get_resource::<Dungeon>().is_some_and(|d| d.floor > 0 && d.realm_profile.is_some())
    {
        matched = Some("secret_realm");
    }
    if matched.is_none()
        && !shown.contains("sect_founding")
        && world.get_resource::<crate::sect::SectState>().is_some_and(|s| s.founded)
    {
        matched = Some("sect_founding");
    }
    if matched.is_none()
        && !shown.contains("first_nemesis")
        && world.get_resource::<crate::nemesis::NemesisBoard>().is_some_and(|nb| !nb.records.is_empty())
    {
        matched = Some("first_nemesis");
    }
    if matched.is_none()
        && !shown.contains("crime_and_masks")
        && world
            .get_resource::<crate::crime_justice::CrimeJusticeState>()
            .is_some_and(|cj| cj.ledgers.values().any(|l| l.unmasked_heat_copper >= 50))
    {
        matched = Some("crime_and_masks");
    }
    if matched.is_none()
        && !shown.contains("auction_and_night_market")
        && (world.get_resource::<WorldState>().is_some_and(|ws| ws.auction_hall_return.is_some())
            || crate::ecology_phenomena::is_ghost_market_open_now(world))
    {
        matched = Some("auction_and_night_market");
    }
    if matched.is_none()
        && !shown.contains("breakthrough_gate")
        && world.get::<Cultivation>(player).is_some_and(|c| {
            world
                .resource::<ContentRegistry>()
                .realms
                .get(&c.realm)
                .is_some_and(|r| c.stage >= r.last_stage() && c.progress * 2 >= r.progress_per_stage)
        })
    {
        matched = Some("breakthrough_gate");
    }
    if matched.is_none()
        && !shown.contains("overworld_and_events")
        && world.get_resource::<WorldState>().is_some_and(|ws| ws.in_overworld_map)
    {
        matched = Some("overworld_and_events");
    }
    if matched.is_none()
        && !shown.contains("weather_shift")
        && crate::world_depth::active_weather_for_player(world) != crate::world_depth::WeatherKind::Clear
    {
        matched = Some("weather_shift");
    }
    if matched.is_none()
        && !shown.contains("annual_festival")
        && crate::festivals::active_festival(world).is_some()
    {
        matched = Some("annual_festival");
    }
    if matched.is_none()
        && !shown.contains("golden_core_prep")
        && world.get::<Cultivation>(player).is_some_and(|c| {
            c.realm == "foundation_establishment"
                && world
                    .resource::<ContentRegistry>()
                    .realms
                    .get("foundation_establishment")
                    .is_some_and(|r| c.stage >= r.last_stage())
        })
    {
        matched = Some("golden_core_prep");
    }
    if matched.is_none()
        && !shown.contains("first_canjuan")
        && world.get::<Inventory>(player).is_some_and(|inv| {
            inv.items.iter().any(|&it| {
                world
                    .get::<ItemKind>(it)
                    .is_some_and(|k| k.0.starts_with("fragment_"))
            })
        })
    {
        matched = Some("first_canjuan");
    }
    if matched.is_none()
        && !shown.contains("first_enchou")
        && world
            .get_resource::<crate::jianghu_code::JianghuCodeState>()
            .is_some_and(|jc| jc.unpaid_debt_count() > 0 || jc.active_feud_count() > 0)
    {
        matched = Some("first_enchou");
    }
    if matched.is_none()
        && !shown.contains("first_storage_container")
        && world.get::<Inventory>(player).is_some_and(|inv| {
            let reg = world.resource::<ContentRegistry>();
            inv.items.iter().any(|&it| {
                world
                    .get::<ItemKind>(it)
                    .and_then(|k| reg.items.get(&k.0))
                    .is_some_and(|d| d.container_kind.is_some())
            })
        })
    {
        matched = Some("first_storage_container");
    }
    if matched.is_none()
        && !shown.contains("first_qi_mishap")
        && world
            .get::<QiMishap>(player)
            .is_some_and(|m| m.reversed_turns > 0 || m.leaky_sword_turns > 0)
    {
        matched = Some("first_qi_mishap");
    }
    if matched.is_none()
        && !shown.contains("first_runaway_pill")
        && (world
            .iter_entities()
            .any(|er| er.get::<Dead>().is_none() && er.get::<SentientPill>().is_some())
            || world
                .get_resource::<crate::chaos::ChaosState>()
                .is_some_and(|cs| cs.pills_escaped > 0))
    {
        matched = Some("first_runaway_pill");
    }
    if matched.is_none()
        && !shown.contains("first_companion")
        && world
            .iter_entities()
            .any(|er| er.get::<Dead>().is_none() && er.get::<Companion>().is_some())
    {
        matched = Some("first_companion");
    }
    if matched.is_none()
        && !shown.contains("first_captive")
        && world
            .iter_entities()
            .any(|er| er.get::<Dead>().is_none() && er.get::<CagedCaptive>().is_some())
    {
        matched = Some("first_captive");
    }
    if matched.is_none()
        && !shown.contains("first_oath_or_disciple")
        && (world
            .get_resource::<crate::oaths::OathLedger>()
            .is_some_and(|ol| !ol.oaths.is_empty())
            || world
                .iter_entities()
                .any(|er| er.get::<SpiritTablet>().is_some())
            || world
                .get::<StableId>(player)
                .is_some_and(|psid| {
                    world
                        .get_resource::<crate::social::SocialGraph>()
                        .is_some_and(|sg| {
                            sg.relations.get(&psid.0).is_some_and(|map| {
                                map.values().any(|rel| {
                                    rel.bonds.contains(&crate::social::Bond::Disciple)
                                        || rel.bonds.contains(&crate::social::Bond::Master)
                                })
                            })
                        })
                }))
    {
        matched = Some("first_oath_or_disciple");
    }
    if matched.is_none()
        && !shown.contains("first_forbidden_organ")
        && (world
            .get::<GraftedOrgans>(player)
            .is_some_and(|g| g.chimera_root.is_some() || !g.records.is_empty())
            || world.get::<Inventory>(player).is_some_and(|inv| {
                inv.items.iter().any(|&it| {
                    world
                        .get::<ItemInstance>(it)
                        .is_some_and(|inst| inst.organ.is_some())
                })
            })
            || world
                .iter_entities()
                .any(|er| er.get::<Dead>().is_none() && er.get::<CorpsePuppet>().is_some()))
    {
        matched = Some("first_forbidden_organ");
    }

    if let Some(tip_id) = matched {
        if let Some(mut tut) = world.get_resource_mut::<TutorialState>() {
            tut.active_jit_tip_id = Some(tip_id.to_string());
        }
        return jit_tip_by_id(tip_id);
    }
    None
}

impl TutorialState {
    pub fn completed_count(&self) -> u32 {
        let mask = self.completed_mask & all_mask_for_chapter(self.chapter);
        mask.count_ones()
    }

    pub fn active_step_index(&self) -> Option<usize> {
        if !self.active || self.completed {
            return None;
        }
        let total = step_count_for_chapter(self.chapter);
        (0..total).find(|&i| (self.completed_mask & (1u8 << i)) == 0)
    }

    pub fn next_hint(&self) -> Option<&'static str> {
        self.next_hint_for(false)
    }

    pub fn next_hint_for(&self, mobile: bool) -> Option<&'static str> {
        if !self.active {
            return None;
        }
        if self.completed {
            return Some("[Tutorial Complete: Walk the Jianghu freely!]");
        }
        if !self.academy_mode && self.chapter == 1 {
            let steps = if mobile { &GUIDED_STEPS_MOBILE } else { &GUIDED_STEPS };
            return self.active_step_index().and_then(|idx| steps.get(idx).copied());
        }
        let steps = steps_for_chapter(self.chapter, mobile);
        self.active_step_index().and_then(|idx| steps.get(idx).copied())
    }

    pub fn current_example_tip(&self) -> &'static str {
        self.current_example_tip_for(false)
    }

    pub fn current_example_tip_for(&self, mobile: bool) -> &'static str {
        if !self.academy_mode && self.chapter == 1 {
            return match self.active_step_index() {
                Some(0) => "Toggle Safe Practice anytime above to cushion lethal hazards while learning.",
                Some(1) => "Meditating restores HP/Qi and advances your realm; open Cult to inspect Meridians.",
                Some(2) => {
                    if mobile {
                        "Caverns hold ore, herbs, and beasts. Tap 'Ascend' on '<' anytime to retreat."
                    } else {
                        "Caverns hold ore, herbs, and beasts. Climb '<' anytime to retreat."
                    }
                }
                Some(3) => {
                    if mobile {
                        "Swap Martial Stances on the bottom bar (Fierce, Yield, Swift, Still) to adapt in combat."
                    } else {
                        "Press 'H' to cycle Martial Stances (Fierce, Yield, Swift, Still) as you fight."
                    }
                }
                Some(4) => "Use Split Storage inside Inventory to sort rings/pouches, and inspect [CURIO] relics before equipping.",
                Some(5) => "After graduating, Smart Dao Tips unlock automatically and 20 hands-on lessons await in the Academy.",
                _ => "Your Guided Journey is complete. Click 'Finish & Close' to unlock Smart Dao Tips and roam freely!",
            };
        }
        let info = chapter_info(self.chapter);
        match (self.chapter, self.active_step_index()) {
            (1, Some(0)) => "Mentor Elder Song adjusts hints live as you finish steps.",
            (1, Some(2)) => {
                if mobile {
                    "Caverns hold ore, herbs, and beasts, tap 'Ascend' on '<' anytime if wounded."
                } else {
                    "Caverns hold ore, herbs, and beasts, climb '<' anytime if wounded."
                }
            }
            (2, Some(2)) => "Compare the Left Jade Spirit Vein (+double Qi rate) against the Right bare stone cell.",
            (3, Some(1..=3)) => "Materials harvested in Stage 1 stamp their hardness & color onto Stage 2 furniture and swords.",
            (3, Some(4)) => "Steady Flame brews safely; notice the East Overdrive cauldron exploded through stone walls!",
            (4, Some(1..=2)) => "Water bath tubs clash violently beside Fire furnaces (-20 score -> Baleful exposure!). Dismantle one to heal the room.",
            (5, Some(0)) => {
                if mobile {
                    "Probing ('Probe Aura') pierces Aura Fog on strangers; weak Elders won't notice, high realms may strike back."
                } else {
                    "Probing ('p') pierces Aura Fog on strangers; weak Elders won't notice, high realms may strike back."
                }
            }
            (6, Some(1)) => "Cart trades settle by NET difference, sell herbs to offset buy costs even with low copper!",
            (6, Some(2)) => "Lock ('🔒') keepsakes so batch sells & Auto-Bag never accidentally move or vend them.",
            (7, Some(_)) => "Rainstorms wet outdoor tiles and empower Water/Lightning; Lantern Festivals refresh yearly with riddles and wishes.",
            (8, Some(_)) => "Switch stances freely with 'H'; Qinggong Cloud-Vault hops cleanly across fences, windows, and cliffs.",
            (9, Some(1)) => "Lightning explodes across Water puddles; Fire + Ice billows Steam-Fog for stealth cover.",
            (9, Some(2)) => "Dianxue strikes acupoints to seal enemy Qi or soothe your own damaged meridians.",
            (9, Some(3)) => "Steam-Fog blocks True-Sight and ranged Sword-Qi locks across narrow corridors.",
            (10, Some(_)) => "Ti Xiu uses 0 Spirit Root; Pure Soul uses Soul-Force; Mind-Sea Xinmo steals NPC vessels.",
            (11, Some(_)) => "Combine Spirit Vein, clean Meridians, Feng Shui, and Biguan Seclusion to lift your Golden Core toward Grade 1 or Grade 0 Dao Core!",
            (12, Some(1)) => "Custom Dao Arts scale with your comprehension & unlocked elemental affinity.",
            (12, Some(2)) => "Natal Fabao bonds directly to your soul, upgrade it alongside your realm breakthroughs.",
            (13, Some(0)) => "Talk to any badged Examiner to pick your Peak and launch a playable Entrance Trial (or 35c Sweeper Chores).",
            (13, Some(1)) => "Follow the pulsing gold tile marker on the map, Orthodox uses Mirror/Pillar/Spar; Monks use Basin/Spar/Brazier; Beggars beg/eavesdrop/spar; Blood-Pit downs 2 initiates!",
            (13, Some(2)) => "Report back to your Examiner to receive your starter robes & Split-Seal Induction Ceremony (prodigies earn direct Inner Disciple!).",
            (14, Some(1)) => "A Thousand-Faces Mask hides your wanted bounty & sectarian face during risky errands.",
            (14, Some(2)) => "3-Round Auctions let you bid, pass, or intimidate rivals over rare contraband lots.",
            (15, Some(_)) => "Sect Merit and Law Doctrines stay unified across both Politics and Governance views (F6).",
            (16, Some(1)) => "Only Rootless (no_root) or abandoned Shattered-Dantian vessels break into the 9-Realm Body-God ladder.",
            (16, Some(2)) => "Zero-Qi Martial Arts bypass silenced meridians & scale dramatically after Limit-Break.",
            (17, Some(_)) => "Equip a veil or clear Huaxing Transformation at Foundation+ to avoid orthodox town alarm.",
            (18, Some(_)) => "Trial Guardians and Examiner Guards must be defeated physically before claiming Clan Heritage or Exam Merit; also explore Cross-World Faith Decrees and Awakened Past-Life Techniques.",
            (19, Some(1)) => "Right-click Gilded Merchant Wu -> Crime / Pickpocket to case sleeves, or muffle the West Alarm Gong with damp silk first!",
            (19, Some(2)) => "Stand beside the Bound Bandit Captive and open F8 Captive Cells to Interrogate, Ransom, Indoctrinate, or Release.",
            (19, Some(3)) => "Party Doctrines sync directly to each companion's Martial Stance, and Share Healing Pills keeps at least 2 pills for you.",
            (20, Some(1)) => "Loophole clauses let you sidestep rigid vows, and enshrining an Ancestral Spirit Tablet opens incense blessings in Clan ('t').",
            (20, Some(2)) => "Harvesting Spirit Roots or Golden Cores carries meridian graft risk; check Aura-Veil provenance inside Physician ('Shift+P').",
            (20, Some(3)) => "The interactive Almanac Duel Desk ('Shift+L') manages 3-Year Duel Pacts, wagers, Mountain-Gate bouts, and impostors.",
            _ => info.live_example,
        }
    }

    pub fn hud_banner(&self) -> Option<String> {
        self.hud_banner_for(false)
    }

    pub fn hud_banner_for(&self, mobile: bool) -> Option<String> {
        let hint = self.next_hint_for(mobile)?;
        if self.completed {
            None
        } else if !self.academy_mode && self.chapter == 1 {
            Some(format!("Tutorial ({}/6): {hint}", self.completed_count()))
        } else {
            let total = step_count_for_chapter(self.chapter);
            Some(format!("Tutorial Ch.{} ({}/{}): {hint}", self.chapter, self.completed_count(), total))
        }
    }
}

pub fn mark_milestone(world: &mut World, flag: u64) {
    if let Some(mut tut) = world.get_resource_mut::<TutorialState>()
        && tut.active
    {
        tut.milestone_flags |= flag;
    }
    tick_tutorial(world);
}

/// Safe Practice rescue: prevents player death inside Tutorial Academy/Safe Practice runs
/// and heals/explains the hazard instead of triggering a hard game-over.
pub fn try_safe_practice_rescue(world: &mut World, entity: Entity) -> bool {
    if world.get::<DirectPlayerControl>(entity).is_none() {
        return false;
    }
    let enabled = world
        .get_resource::<TutorialState>()
        .is_some_and(|t| t.active && t.safe_practice);
    if !enabled {
        return false;
    }
    if let Some(mut h) = world.get_mut::<Health>(entity) {
        h.current = h.max.max(12);
    }
    if let Some(mut q) = world.get_mut::<Qi>(entity) {
        q.current = q.max.max(q.current);
    }
    push_log(
        world,
        "[Safe Practice] Your Mentor's protective jade talisman intercepts lethal harm, restoring HP & Qi so you can retry the step!",
    );
    true
}

/// Keep cauldron blasts & baleful Feng Shui non-lethal under Tutorial Safe Practice.
pub fn safe_practice_guard_hazard(world: &mut World, actor: Entity, cause: &str) {
    if world.get::<DirectPlayerControl>(actor).is_none() {
        return;
    }
    let enabled = world
        .get_resource::<TutorialState>()
        .is_some_and(|t| t.active && t.safe_practice);
    if !enabled {
        return;
    }
    let needs_aid = world.get::<Health>(actor).is_some_and(|h| h.current <= 3);
    if needs_aid {
        if let Some(mut h) = world.get_mut::<Health>(actor) {
            h.current = (h.max / 2).max(8).min(h.max.max(8));
        }
        push_log(
            world,
            format!("[Safe Practice] {cause} would normally maim/kill an unprepared cultivator, HP stabilized!"),
        );
    }
}

/// Mark a non-blocking Chapter-1-only tutorial bit (so loot/combat actions in Ch. 2-18 never corrupt their steps).
pub fn mark_ch1_step(world: &mut World, bit: u8) {
    let is_ch1 = world.get_resource::<TutorialState>().is_some_and(|t| t.active && t.chapter == 1);
    if is_ch1 {
        mark_step(world, bit);
    }
}

/// Record speaking/gifting an NPC without colliding with Ch. 5's Step 1 Probe bit.
pub fn mark_talked_npc(world: &mut World) {
    let ch = world.get_resource::<TutorialState>().filter(|t| t.active).map(|t| t.chapter);
    if let Some(c) = ch {
        if c != 5 {
            mark_step(world, BIT_TALK_ELDER);
        }
        mark_milestone(world, MS_TALKED_NPC);
    }
}

/// Mark a non-blocking tutorial milestone bit.
/// Academy sessions (`academy_mode == true`, including all Ch. 6-18 Masterclasses) are **zero-reward**
/// practice sandboxes; only the live in-run Ch. 1 Willow Ford guided tutorial grants starter keepsakes.
pub fn mark_step(world: &mut World, bit: u8) {
    let finished_info = {
        let Some(mut tut) = world.get_resource_mut::<TutorialState>() else { return };
        let valid_mask = all_mask_for_chapter(tut.chapter);
        if !tut.active || tut.completed || (bit & valid_mask) == 0 || (tut.completed_mask & bit) != 0 {
            return;
        }
        tut.completed_mask |= bit;
        if (tut.completed_mask & valid_mask) == valid_mask {
            tut.completed = true;
            Some((tut.chapter, tut.academy_mode))
        } else {
            None
        }
    };

    if let Some((ch, academy_mode)) = finished_info {
        let grant_keepsake = !academy_mode && ch == 1;
        if grant_keepsake
            && let Some(player) = world
                .query_filtered::<Entity, With<DirectPlayerControl>>()
                .iter(world)
                .next()
        {
            if let Some(mut w) = world.get_mut::<Wallet>(player) {
                w.add(CurrencyKind::SpiritStone, 1);
            }
            crate::cultivation::gain_soul_exp(world, player, 15);
            if let Some(pill) = crate::items::spawn_standard_item(world, "qi_gathering_pill")
                && let Some(mut inv) = world.get_mut::<Inventory>(player)
            {
                inv.items.push(pill);
            }
        }
        let _ = world.resource::<GameTime>().ticks;
        let ch_name = chapter_info(ch).title;
        if grant_keepsake {
            push_log(
                world,
                "Guided Journey complete! (+1 Spirit Stone, +1 Qi-Gathering Pill, +15 Soul exp). Smart Dao Tips are now active, and 20 hands-on lessons await anytime in the Tutorial Academy!",
            );
        } else {
            push_log(
                world,
                format!("{ch_name} complete! (Zero-reward practice sandbox, try another Academy chapter or start a real run.)"),
            );
        }
    }
}

fn has_item_in_player_bag(world: &mut World, player: Entity, item_id: &str) -> bool {
    let Some(inv) = world.get::<Inventory>(player) else { return false };
    let mut found = false;
    for &ie in &inv.items {
        if world.get::<ItemKind>(ie).is_some_and(|k| k.0 == item_id) {
            found = true;
            break;
        }
    }
    found
}

/// Inspect live simulation state each player turn so out-of-order play marks tutorial progress cleanly.
pub fn tick_tutorial(world: &mut World) {
    let (active, ch, flags) = {
        let Some(t) = world.get_resource::<TutorialState>() else { return };
        (t.active && !t.completed, t.chapter, t.milestone_flags)
    };
    if !active {
        return;
    }
    let player = world
        .query_filtered::<Entity, With<DirectPlayerControl>>()
        .iter(world)
        .next();
    let meditating = player.is_some_and(|p| world.get::<Meditating>(p).is_some());

    match ch {
        1 => {
            let floor = world.resource::<Dungeon>().floor;
            let in_ow = world.resource::<WorldState>().in_overworld_map;
            if meditating {
                mark_step(world, BIT_MEDITATE);
            }
            if floor >= 1 {
                mark_step(world, BIT_ENTER_CAVERN);
            }
            if in_ow {
                mark_step(world, BIT_OVERWORLD);
            }
        }
        2 => {
            // 0: Talk Elder (BIT_TALK_ELDER handled in interact.rs)
            // 1: Mend injured meridian OR study Azure Cloud Sutra
            if let Some(p) = player {
                let no_injured_meridian = world
                    .get::<Body>(p)
                    .is_some_and(|b| !b.parts.iter().any(|pt| pt.internal && pt.condition != PartCondition::Healthy));
                let studied_sutra = world
                    .get::<Cultivation>(p)
                    .and_then(|c| c.method.as_deref())
                    == Some("azure_cloud_sutra");
                if no_injured_meridian || studied_sutra {
                    mark_step(world, 1 << 1);
                }
                // 2: Reach full bottleneck ready for Breakthrough (e.g. by meditating on Left Chamber Spirit Vein [7,8])
                let at_bn = world.get::<Cultivation>(p).is_some_and(|c| {
                    world
                        .resource::<ContentRegistry>()
                        .realms
                        .get(&c.realm)
                        .is_some_and(|r| c.stage >= r.last_stage() && c.progress >= r.progress_per_stage)
                });
                let qi_full = world.get::<Qi>(p).is_none_or(|q| q.current >= q.max);
                if at_bn && qi_full {
                    mark_step(world, 1 << 2);
                }
                // 3: Breakthrough attempted or left qi_condensation
                let advanced = world
                    .get::<Cultivation>(p)
                    .is_some_and(|c| c.realm != "qi_condensation");
                if (flags & MS_BREAKTHROUGH_ATTEMPTED) != 0 || advanced {
                    mark_step(world, 1 << 3);
                }
            }
        }
        3 => {
            // 0: Talk Mentor Master Lu (BIT_TALK_ELDER)
            // 1: Harvested resource node
            if (flags & MS_HARVESTED_NODE) != 0 {
                mark_step(world, 1 << 1);
            }
            // 2: Stage 1 plank in bag
            if let Some(p) = player {
                if has_item_in_player_bag(world, p, "timber_plank") {
                    mark_step(world, 1 << 2);
                }
                // 3: Stage 2 furniture kit in bag or placed
                if has_item_in_player_bag(world, p, "furniture_kit") || (flags & MS_ARCHITECT_OR_KIT) != 0 {
                    mark_step(world, 1 << 3);
                }
            }
            // 4: Cauldron brewed
            if (flags & MS_CAULDRON_BREWED) != 0 {
                mark_step(world, 1 << 4);
            }
        }
        4 => {
            // 0: Talk Mentor Geomancer Lin (BIT_TALK_ELDER)
            // 1: Toggle Live Feng Shui Overlay (Shift+F)
            if (flags & MS_FENG_SHUI_OVERLAY) != 0 {
                mark_step(world, 1 << 1);
            }
            // 2: Right Comparison Chamber Clash Cleared!
            let clash = crate::dongfu::evaluate_feng_shui(world, GridPos::new(23, 7)).element_clash;
            if !clash {
                mark_step(world, 1 << 2);
            }
            // 3: Build via Architect Mode OR assemble Furniture Kit
            if (flags & MS_ARCHITECT_OR_KIT) != 0 {
                mark_step(world, 1 << 3);
            }
        }
        5 => {
            // 0: Probe or inspect Veiled Wanderer
            if (flags & MS_PROBED_OR_INSPECTED_NPC) != 0 {
                mark_step(world, 1 << 0);
            }
            // 1: Talk/Gift or open Quests / Sect panel
            if (flags & (MS_TALKED_NPC | MS_SOCIAL_OR_QUEST_PANEL)) != 0 {
                mark_step(world, 1 << 1);
            }
            // 2: Enter Continental Overworld
            if world.resource::<WorldState>().in_overworld_map {
                mark_step(world, 1 << 2);
            }
            // 3: Open Zoomable World Atlas
            if (flags & MS_OPENED_WORLD_ATLAS) != 0 {
                mark_step(world, 1 << 3);
            }
        }
        6 => {
            // Sequential: 0 Talk Merchant -> 1 Haggle/Cart -> 2 Auto-Bag/Lock -> 3 Plant Herb Seed
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & 1) != 0 && (flags & MS_STALL_HAGGLE_OR_CART) != 0 {
                mark_step(world, 1 << 1);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 1)) != 0 && (flags & MS_AUTO_BAG_OR_LOCK) != 0 {
                mark_step(world, 1 << 2);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 2)) != 0 && (flags & MS_FARM_PLOT) != 0 {
                mark_step(world, 1 << 3);
            }
        }
        7 => {
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & 1) != 0 && (flags & (MS_TIANJI_MASK_OR_RUMOR | MS_CLAN_OR_GATE | MS_SOCIAL_OR_QUEST_PANEL)) != 0 {
                mark_step(world, 1 << 1);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            let th_done = world.get_resource::<crate::teahouse::TeahouseState>().is_some_and(|th| {
                th.active_drink.is_some() || th.chapters_heard > 0
            });
            if (mask & (1 << 1)) != 0 && (th_done || (flags & MS_WEATHER_INN_OR_FESTIVAL) != 0) {
                mark_step(world, 1 << 2);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            let fest_done = world.get_resource::<crate::festivals::FestivalState>().is_some_and(|fs| {
                fs.lanterns_released > 0
                    || fs.mid_autumn_toasts > 0
                    || fs.qingming_offerings > 0
                    || fs.ghost_trades_made > 0
            });
            if (mask & (1 << 2)) != 0 && fest_done {
                mark_step(world, 1 << 3);
            }
        }
        8 => {
            let mask = world.resource::<TutorialState>().completed_mask;
            let stance_changed = player.is_some_and(|p| {
                crate::martial_arts::active_stance(world, p) != crate::martial_arts::MartialStance::Still
            });
            if (mask & 1) != 0 && stance_changed {
                mark_step(world, 1 << 1);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            let vaulted = player
                .and_then(|p| world.get::<GridPos>(p))
                .is_some_and(|gp| gp.x <= 9);
            let hurled = world
                .get_resource::<crate::teahouse::TeahouseState>()
                .is_some_and(|th| th.furniture_hurled > 0);
            if (mask & (1 << 1)) != 0 && (vaulted || hurled || (flags & MS_MARTIAL_CHOREOGRAPHY) != 0) {
                mark_step(world, 1 << 2);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            let sword_xp = player.is_some_and(|p| {
                crate::martial_arts::weapon_intent_exp(world, p, crate::martial_arts::WeaponIntentKind::Sword) > 0
            });
            let puppet_hurt = world.iter_entities().any(|e| {
                e.get::<DisplayName>().is_some_and(|d| d.0.contains("Stance Sparring Puppet"))
                    && e.get::<Health>().is_some_and(|h| h.current < h.max)
            });
            if (mask & (1 << 2)) != 0 && (sword_xp || puppet_hurt || (flags & MS_ZERO_QI_MARTIAL) != 0) {
                mark_step(world, 1 << 3);
            }
        }
        9 => {
            // Sequential step gating: 0 Talk -> 1 Elemental Chemistry/Tech -> 2 Dianxue/Medicine -> 3 SteamFog Cover
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & 1) != 0 && (flags & MS_ELEMENTAL_OR_STEAM) != 0 {
                mark_step(world, 1 << 1);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 1)) != 0 && (flags & MS_DIANXUE_OR_MEDICINE) != 0 {
                mark_step(world, 1 << 2);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 2)) != 0
                && let Some(p) = player
                && let Some(pos) = world.get::<GridPos>(p).copied()
            {
                let in_steam = world
                    .resource::<SurfaceMap>()
                    .0
                    .get(&pos)
                    .is_some_and(|c| c.kind == SurfaceKind::SteamFog);
                if in_steam || pos.chebyshev(GridPos::new(22, 8)) <= 1 {
                    mark_step(world, 1 << 3);
                }
            }
        }
        10 => {
            // 0: Talk Mentor Sovereign Wuhen (BIT_TALK_ELDER)
            let ap = world.resource::<crate::ascension_paths::AscensionPathsState>();
            let crux = ap.tixiu.crucible_progress;
            let shackled = ap.tixiu.shackles_worn;
            let tier = ap.tixiu.realm.tier();
            // 1: Feast Beast Meat or Wear 500kg Shackles
            if crux > 0 || shackled {
                mark_step(world, 1 << 1);
            }
            // 2: Boiling Yao-Blood Bath (>=30 crucible) or Body Realm advancement
            if crux >= 30 || tier >= 1 {
                mark_step(world, 1 << 2);
            }
            // 3: Pure Soul Sovereign Art used
            if (flags & MS_SOUL_ART_USED) != 0 {
                mark_step(world, 1 << 3);
            }
        }
        11 => {
            let mask = world.resource::<TutorialState>().completed_mask;
            let manual_done = world
                .get_resource::<crate::manuals::ManualFragmentState>()
                .is_some_and(|ms| {
                    !ms.completed_sets.is_empty()
                        || ms.mode == crate::manuals::CultivationMode::Reversed
                        || ms.deduction_attempts > 0
                });
            if (mask & 1) != 0 && (manual_done || (flags & MS_GOLDEN_CORE_OR_MANUAL) != 0) {
                mark_step(world, 1 << 1);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            let biguan_done = world
                .get_resource::<crate::cultivation::crucible::CultivationRitualState>()
                .is_some_and(|rs| rs.biguan_sessions > 0);
            if (mask & (1 << 1)) != 0 && biguan_done {
                mark_step(world, 1 << 2);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            let in_gc = player.is_some_and(|p| {
                world
                    .get::<Cultivation>(p)
                    .is_some_and(|c| c.realm == "golden_core")
            });
            if (mask & (1 << 2)) != 0 && (in_gc || (flags & MS_BREAKTHROUGH_ATTEMPTED) != 0) {
                mark_step(world, 1 << 3);
            }
        }
        12 => {
            // Sequential: 0 Talk Sword-Sage -> 1 Stele / Custom Art -> 2 Natal Fabao -> 3 Cauldron Brew
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & 1) != 0 && (flags & MS_CUSTOM_ART) != 0 {
                mark_step(world, 1 << 1);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 1)) != 0 && (flags & MS_NATAL_FABAO) != 0 {
                mark_step(world, 1 << 2);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 2)) != 0 && (flags & MS_CAULDRON_BREWED) != 0 {
                mark_step(world, 1 << 3);
            }
        }
        13 => {
            // Sequential: 0 Talk/Start Examiner -> 1 Clear Physical Stages -> 2 Turn In Induction -> 3 Sect Hub -> 4 Formation Flag
            let (trial_active, trial_ready) = world
                .get_resource::<crate::sect_politics::SectPoliticsState>()
                .and_then(|p| p.active_trial.as_ref())
                .map_or((false, false), |t| (true, t.ready_to_turn_in()));
            if trial_active || (flags & MS_SECT_TRIAL) != 0 {
                mark_step(world, 1 << 0);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & 1) != 0 && (trial_ready || (flags & MS_SECT_TRIAL) != 0) {
                mark_step(world, 1 << 1);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 1)) != 0 && (flags & MS_SECT_TRIAL) != 0 {
                mark_step(world, 1 << 2);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 2)) != 0 && (flags & MS_SECT_PANEL) != 0 {
                mark_step(world, 1 << 3);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 3)) != 0 && (flags & MS_FORMATION_OR_SIEGE) != 0 {
                mark_step(world, 1 << 4);
            }
        }
        14 => {
            // Sequential: 0 Talk Nine-Knot Elder -> 1 Mask/Eavesdrop/Rumor -> 2 Auction -> 3 Sealing Banner
            let mask = world.resource::<TutorialState>().completed_mask;
            let wearing_mask = world.resource::<crate::tianji_scrolls::TianjiState>().mask_active
                || player.is_some_and(|p| {
                    world.get::<Body>(p).is_some_and(|b| {
                        b.equipped().any(|it| {
                            world
                                .get::<ItemKind>(it)
                                .is_some_and(|k| matches!(k.0.as_str(), "thousand_faces_mask" | "porcelain_fox_mask"))
                        })
                    })
                });
            if (mask & 1) != 0 && ((flags & MS_TIANJI_MASK_OR_RUMOR) != 0 || wearing_mask) {
                mark_step(world, 1 << 1);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 1)) != 0 && (flags & MS_AUCTION_BID) != 0 {
                mark_step(world, 1 << 2);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 2)) != 0 && (flags & MS_SEALING_FLAG) != 0 {
                mark_step(world, 1 << 3);
            }
        }
        15 => {
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & 1) != 0 && (flags & (MS_SECT_PANEL | MS_SECT_COMMANDER_ACTION)) != 0 {
                mark_step(world, 1 << 1);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 1)) != 0 && (flags & MS_SECT_COMMANDER_ACTION) != 0 {
                mark_step(world, 1 << 2);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 2)) != 0 && (flags & (MS_TIANJI_MASK_OR_RUMOR | MS_CLAN_OR_GATE)) != 0 {
                mark_step(world, 1 << 3);
            }
        }
        16 => {
            // Sequential: 0 Talk Abbot -> 1 Body-God Limit-Break -> 2 Zero-Qi Martial Art -> 3 Clan/Gate
            let unbound_tier = world.resource::<crate::ascension_paths::AscensionPathsState>().tixiu.unbound_flesh_tier;
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & 1) != 0 && ((flags & MS_BODY_LIMIT_BREAK) != 0 || unbound_tier >= 1) {
                mark_step(world, 1 << 1);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 1)) != 0 && (flags & MS_ZERO_QI_MARTIAL) != 0 {
                mark_step(world, 1 << 2);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 2)) != 0 && (flags & MS_CLAN_OR_GATE) != 0 {
                mark_step(world, 1 << 3);
            }
        }
        17 => {
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & 1) != 0 && (flags & (MS_PROBED_OR_INSPECTED_NPC | MS_SPECIES_OR_XINMO_ACT | MS_CLAN_OR_GATE)) != 0 {
                mark_step(world, 1 << 1);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 1)) != 0 && (flags & MS_SPECIES_OR_XINMO_ACT) != 0 {
                mark_step(world, 1 << 2);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 2)) != 0 && (flags & MS_TIANJI_MASK_OR_RUMOR) != 0 {
                mark_step(world, 1 << 3);
            }
        }
        18 => {
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & 1) != 0 && (flags & (MS_HEAVEN_OR_DIYU_ACT | MS_CLAN_OR_GATE)) != 0 {
                mark_step(world, 1 << 1);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 1)) != 0 && (flags & MS_HEAVEN_OR_DIYU_ACT) != 0 {
                mark_step(world, 1 << 2);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 2)) != 0
                && ((flags & MS_HEAVEN_OR_DIYU_ACT) != 0
                    || world
                        .get_resource::<crate::diyu_celestial::CelestialDiyuState>()
                        .is_some_and(|cd| cd.in_diyu_yellow_springs))
            {
                mark_step(world, 1 << 3);
            }
        }
        19 => {
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & 1) != 0 && (flags & MS_CRIME_OR_STEALTH) != 0 {
                mark_step(world, 1 << 1);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 1)) != 0 && (flags & MS_CAPTIVE_ACTION) != 0 {
                mark_step(world, 1 << 2);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 2)) != 0 && (flags & MS_COMPANION_ACTION) != 0 {
                mark_step(world, 1 << 3);
            }
        }
        20 => {
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & 1) != 0 && (flags & MS_OATH_DISCIPLE_OR_TABLET) != 0 {
                mark_step(world, 1 << 1);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 1)) != 0 && (flags & MS_FORBIDDEN_ORGAN) != 0 {
                mark_step(world, 1 << 2);
            }
            let mask = world.resource::<TutorialState>().completed_mask;
            if (mask & (1 << 2)) != 0 && (flags & MS_DUEL_OR_PILL_LURE) != 0 {
                mark_step(world, 1 << 3);
            }
        }
        _ => {}
    }
}

fn find_walkable_tile_matching(world: &World, mut pred: impl FnMut(Tile) -> bool, near: GridPos) -> Option<GridPos> {
    let map = world.resource::<TileMap>();
    let mut best: Option<(i32, GridPos)> = None;
    for y in 0..map.height() {
        for x in 0..map.width() {
            let gp = GridPos::new(x, y);
            if pred(map.get(gp)) {
                let d = gp.chebyshev(near);
                if best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, gp));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

fn find_nearest_npc_matching(world: &mut World, near: GridPos, hostile: bool, substr: Option<&str>) -> Option<(GridPos, String)> {
    let mut best: Option<(i32, GridPos, String)> = None;
    let mut q = world.query_filtered::<(&GridPos, &DisplayName, Option<&HostileAi>, Option<&NeutralAi>), (With<CreatureKind>, Without<DirectPlayerControl>, Without<Dead>)>();
    for (p, dn, hai, _nai) in q.iter(world) {
        if hai.is_some() != hostile {
            continue;
        }
        if let Some(sub) = substr
            && !dn.0.to_ascii_lowercase().contains(sub)
        {
            continue;
        }
        let d = p.chebyshev(near);
        if best.as_ref().is_none_or(|(bd, _, _)| d < *bd) {
            best = Some((d, *p, dn.0.clone()));
        }
    }
    best.map(|(_, p, n)| (p, n))
}

fn find_nearest_ground_item(world: &mut World, near: GridPos) -> Option<(GridPos, String)> {
    let mut best: Option<(i32, GridPos, String)> = None;
    let mut q = world.query_filtered::<(&GridPos, &DisplayName), With<ItemKind>>();
    for (p, dn) in q.iter(world) {
        let d = p.chebyshev(near);
        if best.as_ref().is_none_or(|(bd, _, _)| d < *bd) {
            best = Some((d, *p, dn.0.clone()));
        }
    }
    best.map(|(_, p, n)| (p, n))
}

fn required_items_for_step(ch: u8, step: Option<usize>) -> &'static [&'static str] {
    match (ch, step) {
        (2, Some(1)) => &["meridian_mending_pill", "azure_cloud_manual"],
        (3, Some(3)) => &["cloth_bolt"],
        (3, Some(4)) => &["blood_ginseng", "lingzhi"],
        (4, Some(3)) => &["furniture_kit", "timber_plank"],
        (6, Some(2)) => &["cosmos_storage_ring", "herb_satchel", "jade_pill_gourd"],
        (6, Some(3)) => &["spirit_herb_seed"],
        (8, Some(1)) => &["spirit_iron_jian", "frost_jade_jian"],
        (10, Some(2)) => &["yao_blood_tub_essence"],
        (11, Some(1)) => &["fragment_nine_yin_upper", "fragment_nine_yin_middle", "fragment_nine_yin_lower"],
        (12, Some(3)) => &["blood_ginseng", "frost_lotus", "lingzhi"],
        (13, Some(4)) => &["spirit_array_flag", "ward_array_flag", "trap_array_flag"],
        (14, Some(1)) => &["thousand_faces_mask"],
        (14, Some(3)) => &["sealing_array_banner"],
        (17, Some(3)) => &["silk_face_veil", "porcelain_fox_mask"],
        (18, Some(3)) => &["counterfeit_joss_paper", "soul_cleansing_incense"],
        (20, Some(1)) => &["ancestral_spirit_tablet"],
        _ => &[],
    }
}

fn find_missing_tutorial_item(
    world: &mut World,
    ppos: GridPos,
    item_ids: &[&str],
) -> Option<(GridPos, String, bool)> {
    let player = world
        .query_filtered::<Entity, With<DirectPlayerControl>>()
        .iter(world)
        .next()?;
    let owns_any = world.get::<Inventory>(player).is_some_and(|inv| {
        inv.items.iter().any(|&ie| {
            world
                .get::<ItemKind>(ie)
                .is_some_and(|k| item_ids.contains(&k.0.as_str()))
        })
    }) || world.get::<Body>(player).is_some_and(|b| {
        b.equipped().any(|ie| {
            world
                .get::<ItemKind>(ie)
                .is_some_and(|k| item_ids.contains(&k.0.as_str()))
        })
    });
    if owns_any {
        return None;
    }

    // 1. Prefer nearest matching item resting directly on a ground tile.
    let mut best_floor: Option<(i32, GridPos, String)> = None;
    let mut q_floor = world.query::<(&GridPos, &ItemKind, &DisplayName)>();
    for (pos, kind, dn) in q_floor.iter(world) {
        if item_ids.contains(&kind.0.as_str()) {
            let d = pos.chebyshev(ppos);
            if best_floor.as_ref().is_none_or(|(bd, _, _)| d < *bd) {
                best_floor = Some((d, *pos, dn.0.clone()));
            }
        }
    }
    if let Some((_, pos, name)) = best_floor {
        return Some((pos, format!("Pick up (g): {name}"), false));
    }

    // 2. Otherwise point to the nearest Supply Chest holding one of the required items.
    let mut best_chest: Option<(i32, GridPos, String)> = None;
    let mut q_chest = world.query::<(&GridPos, &PlacedFurniture, &Inventory, Option<&DisplayName>)>();
    for (pos, _pf, inv, dn) in q_chest.iter(world) {
        let holds_match = inv.items.iter().any(|&ie| {
            world
                .get::<ItemKind>(ie)
                .is_some_and(|k| item_ids.contains(&k.0.as_str()))
        });
        if holds_match {
            let d = pos.chebyshev(ppos);
            let cname = dn.map_or_else(|| "Supply Chest".to_string(), |n| n.0.clone());
            if best_chest.as_ref().is_none_or(|(bd, _, _)| d < *bd) {
                best_chest = Some((d, *pos, cname));
            }
        }
    }
    best_chest.map(|(_, pos, name)| (pos, format!("Open Chest: {name}"), true))
}

fn resolve_pulse_target(
    world: &mut World,
    ch: u8,
    step: Option<usize>,
) -> (Option<(i32, i32)>, String, String, Option<bool>) {
    let ppos = world
        .query_filtered::<&GridPos, With<DirectPlayerControl>>()
        .iter(world)
        .next()
        .copied()
        .unwrap_or(GridPos::new(1, 1));
    let req = required_items_for_step(ch, step);
    let skip_req = ch == 11
        && step == Some(1)
        && world
            .get_resource::<crate::manuals::ManualFragmentState>()
            .is_some_and(|ms| {
                !ms.completed_sets.is_empty()
                    || ms.mode == crate::manuals::CultivationMode::Reversed
            });
    if !req.is_empty()
        && !skip_req
        && let Some((pos, label, is_chest)) = find_missing_tutorial_item(world, ppos, req)
    {
        return (Some((pos.x, pos.y)), label, String::new(), Some(is_chest));
    }
    let floor = world.resource::<Dungeon>().floor;
    let (tile, lbl, hud) = match (ch, step) {
        (1, Some(0)) => {
            if let Some((pos, name)) = find_nearest_npc_matching(world, ppos, false, Some("elder"))
                .or_else(|| find_nearest_npc_matching(world, ppos, false, None))
            {
                (Some((pos.x, pos.y)), format!("Talk: {name}"), String::new())
            } else {
                (None, String::new(), String::new())
            }
        }
        (1, Some(1)) => (None, String::new(), "meditate".to_string()),
        (1, Some(2)) => {
            if let Some(pos) = find_walkable_tile_matching(world, |t| t == Tile::StairsDown, ppos) {
                (Some((pos.x, pos.y)), "Enter Cavern (>)".to_string(), String::new())
            } else {
                (None, String::new(), String::new())
            }
        }
        (1, Some(3)) => {
            if let Some((pos, name)) = find_nearest_npc_matching(world, ppos, true, None) {
                (Some((pos.x, pos.y)), format!("Strike: {name}"), "hotbar_1".to_string())
            } else {
                (None, String::new(), "hotbar_1".to_string())
            }
        }
        (1, Some(4)) => {
            if let Some((pos, name)) = find_nearest_ground_item(world, ppos) {
                (Some((pos.x, pos.y)), format!("Loot (g): {name}"), "inventory".to_string())
            } else {
                (None, String::new(), "inventory".to_string())
            }
        }
        (1, Some(5)) => {
            if floor >= 1 {
                let up = find_walkable_tile_matching(world, |t| t == Tile::StairsUp, ppos);
                (up.map(|p| (p.x, p.y)), "Climb Up (<)".to_string(), String::new())
            } else {
                (None, String::new(), "overworld".to_string())
            }
        }
        (2, Some(0)) => (Some((14, 9)), "Mentor Elder Qingxuan".to_string(), String::new()),
        (2, Some(1)) => (None, String::new(), "inventory".to_string()),
        (2, Some(2)) => (Some((7, 8)), "Spirit Vein (7,8)".to_string(), "meditate".to_string()),
        (2, Some(3)) => (None, String::new(), "cultivation".to_string()),
        (3, Some(0)) => (Some((14, 9)), "Mentor Master Lu".to_string(), String::new()),
        (3, Some(1)) => (Some((5, 6)), "Harvest Ironwood".to_string(), String::new()),
        (3, Some(2)) => (Some((9, 6)), "Sawhorse Bench".to_string(), "crafting".to_string()),
        (3, Some(3)) => (Some((9, 8)), "Joiner Workbench".to_string(), "crafting".to_string()),
        (3, Some(4)) => (Some((21, 7)), "Steady Cauldron".to_string(), "crafting".to_string()),
        (4, Some(0)) => (Some((15, 12)), "Mentor Geomancer Lin".to_string(), String::new()),
        (4, Some(1)) => (None, String::new(), "feng_shui_overlay".to_string()),
        (4, Some(2)) => (Some((22, 7)), "Dismantle Clash".to_string(), String::new()),
        (4, Some(3)) => (None, String::new(), "architect".to_string()),
        (5, Some(0)) => (Some((17, 9)), "Probe Wanderer".to_string(), "profile".to_string()),
        (5, Some(1)) => (Some((13, 9)), "Mentor / Quests".to_string(), "quests".to_string()),
        (5, Some(2)) => (None, String::new(), "overworld".to_string()),
        (5, Some(3)) => (None, String::new(), "world_atlas".to_string()),
        (6, Some(0)) => (Some((11, 8)), "Merchant Shen".to_string(), String::new()),
        (6, Some(1)) => (Some((11, 9)), "Market Stall Counter".to_string(), String::new()),
        (6, Some(2)) => (None, String::new(), "inventory".to_string()),
        (6, Some(3)) => (Some((22, 8)), "Spirit Garden Plot".to_string(), "inventory".to_string()),
        (7, Some(0)) => (Some((14, 9)), "Storyteller Tea-Master Chen".to_string(), String::new()),
        (7, Some(1)) => (None, String::new(), "jianghu".to_string()),
        (7, Some(2)) => (Some((11, 8)), "Tea Table / Storyteller".to_string(), String::new()),
        (7, Some(3)) => (Some((21, 9)), "Sky Lantern Stand".to_string(), String::new()),
        (8, Some(0)) => (Some((14, 9)), "Sword-Master Qiu".to_string(), String::new()),
        (8, Some(1)) => (None, String::new(), String::new()),
        (8, Some(2)) => (Some((10, 9)), "Qinggong Fence / Tea Table".to_string(), String::new()),
        (8, Some(3)) => (Some((20, 9)), "Stance Sparring Puppet".to_string(), "hotbar_1".to_string()),
        (9, Some(0)) => (Some((14, 9)), "Physician Hua".to_string(), String::new()),
        (9, Some(1)) => (Some((7, 8)), "Elemental Puddle".to_string(), "hotbar_1".to_string()),
        (9, Some(2)) => (None, String::new(), "jianghu".to_string()),
        (9, Some(3)) => (Some((22, 8)), "Steam-Fog Cover".to_string(), String::new()),
        (10, Some(0)) => (Some((15, 9)), "Mentor Wuhen".to_string(), String::new()),
        (10, Some(1)) => (None, String::new(), "cultivation".to_string()),
        (10, Some(2)) => (Some((6, 8)), "Blood Bath".to_string(), "cultivation".to_string()),
        (10, Some(3)) => (None, String::new(), "cultivation".to_string()),
        (11, Some(0)) => (Some((14, 9)), "Patriarch Jindan".to_string(), String::new()),
        (11, Some(1)) => (None, String::new(), "cultivation".to_string()),
        (11, Some(2)) => (Some((7, 8)), "Jade Spirit Vein (Biguan)".to_string(), "cultivation".to_string()),
        (11, Some(3)) => (None, String::new(), "cultivation".to_string()),
        (12, Some(0)) => (Some((14, 9)), "Sword-Sage Yan".to_string(), String::new()),
        (12, Some(1)) => (Some((8, 7)), "Sword-Scar Stele".to_string(), "cultivation".to_string()),
        (12, Some(2)) => (None, String::new(), "crafting".to_string()),
        (12, Some(3)) => (Some((22, 8)), "Alchemy Tripod".to_string(), "crafting".to_string()),
        (13, Some(0)) => (Some((8, 6)), "Faction Examiners".to_string(), String::new()),
        (13, Some(1)) | (13, Some(2)) => {
            if let Some((gp, lbl)) = crate::sect_trials::active_trial_pulse_target(world) {
                (Some((gp.x, gp.y)), lbl, String::new())
            } else {
                (Some((8, 6)), "Talk to Examiner".to_string(), String::new())
            }
        }
        (13, Some(3)) => (None, String::new(), "sect".to_string()),
        (13, Some(4)) => (Some((16, 17)), "Mountain Gate".to_string(), "inventory".to_string()),
        (14, Some(0)) => (Some((11, 9)), "Nine-Knot Elder Qi".to_string(), String::new()),
        (14, Some(1)) => (None, String::new(), "jianghu".to_string()),
        (14, Some(2)) => (Some((19, 9)), "Veiled Shadow Broker".to_string(), String::new()),
        (14, Some(3)) => (Some((14, 12)), "Anchor Sealing Array".to_string(), "inventory".to_string()),
        (15, Some(0)) => (Some((14, 9)), "Junior Steward Mei".to_string(), String::new()),
        (15, Some(1)) | (15, Some(2)) => (None, String::new(), "sect".to_string()),
        (15, Some(3)) => (None, String::new(), "jianghu".to_string()),
        (16, Some(0)) => (Some((14, 9)), "Abbot Vajra-Fist".to_string(), String::new()),
        (16, Some(1)) => (None, String::new(), "cultivation".to_string()),
        (16, Some(2)) => (Some((21, 9)), "Sparring Construct".to_string(), "hotbar_1".to_string()),
        (16, Some(3)) => (None, String::new(), "jianghu".to_string()),
        (17, Some(0)) => (Some((14, 9)), "Beast-Kin Guide Bai".to_string(), String::new()),
        (17, Some(1)) | (17, Some(2)) => (None, String::new(), "cultivation".to_string()),
        (17, Some(3)) => (None, String::new(), "jianghu".to_string()),
        (18, Some(0)) => (Some((14, 9)), "Astral Herald Lin".to_string(), String::new()),
        (18, Some(1)) | (18, Some(2)) => (None, String::new(), "heaven".to_string()),
        (18, Some(3)) => (None, String::new(), "diyu".to_string()),
        (19, Some(0)) => (Some((14, 9)), "Rogue-Captain Han".to_string(), String::new()),
        (19, Some(1)) => (Some((7, 9)), "Gilded Merchant Wu / Gong".to_string(), "crime".to_string()),
        (19, Some(2)) => (Some((20, 7)), "Bound Bandit Captive".to_string(), "jianghu".to_string()),
        (19, Some(3)) => (Some((13, 12)), "Companion Swordsman Su".to_string(), "companions".to_string()),
        (20, Some(0)) => (Some((14, 9)), "Elder Mo".to_string(), String::new()),
        (20, Some(1)) => (Some((11, 8)), "Disciple Lin / Altar".to_string(), "jianghu".to_string()),
        (20, Some(2)) => (Some((18, 9)), "Fallen Cultivator Corpse".to_string(), "jianghu".to_string()),
        (20, Some(3)) => (None, String::new(), "jianghu".to_string()),
        _ => (None, String::new(), String::new()),
    };
    (tile, lbl, hud, None)
}

pub fn build_tutorial_ui_snapshot(sim: &mut Simulation) -> TutorialUiSnapshot {
    build_tutorial_ui_snapshot_for(sim, false)
}

pub fn build_tutorial_ui_snapshot_for(sim: &mut Simulation, mobile: bool) -> TutorialUiSnapshot {
    if sim.tutorial_state().active && !sim.tutorial_state().completed {
        tick_tutorial(sim.world_mut());
    }
    let (active, academy_mode, ch, completed, safe_practice, step_idx, mut worked_example, objective) = {
        let tut = sim.tutorial_state();
        let steps: &'static [&'static str] = if !tut.academy_mode && tut.chapter == 1 {
            if mobile { &GUIDED_STEPS_MOBILE } else { &GUIDED_STEPS }
        } else {
            steps_for_chapter(tut.chapter, mobile)
        };
        let idx = tut.active_step_index();
        let obj = idx
            .and_then(|i| steps.get(i).copied())
            .unwrap_or(if !tut.academy_mode && tut.chapter == 1 {
                "Guided Journey complete! Click 'Finish & Close' to continue with Smart Dao Tips."
            } else {
                "Chapter complete! Review any chapter in the Academy or continue cleanly."
            });
        (
            tut.active,
            tut.academy_mode,
            tut.chapter,
            tut.completed,
            tut.safe_practice,
            idx,
            tut.current_example_tip_for(mobile).to_string(),
            obj.to_string(),
        )
    };
    let info = chapter_info(ch);
    let chapter_title = if !academy_mode && ch == 1 {
        "Guided Journey".to_string()
    } else {
        info.title.to_string()
    };
    let step_total = info.steps.len();
    let step_title = if completed {
        format!("Complete ({step_total}/{step_total})")
    } else {
        format!("Step {}/{}", (step_idx.unwrap_or(0) + 1).min(step_total), step_total)
    };
    let (target_tile, target_tile_label, target_hud_action, pickup_hint_is_chest) = if active && !completed {
        resolve_pulse_target(sim.world_mut(), ch, step_idx)
    } else if let Some((gp, lbl)) = crate::sect_trials::active_trial_pulse_target(sim.world()) {
        (Some((gp.x, gp.y)), lbl, String::new(), None)
    } else {
        (None, String::new(), String::new(), None)
    };
    if let Some(is_chest) = pickup_hint_is_chest {
        let prefix = if is_chest {
            if mobile {
                "First walk beside the pulsing Supply Chest and tap it -> 'Open Storage' to grab your supplies. "
            } else {
                "First stand beside the pulsing Supply Chest and right-click -> 'Open Storage' to grab your supplies. "
            }
        } else if mobile {
            "First walk onto the pulsing item and tap 'Get' to pick it up. "
        } else {
            "First walk onto the pulsing item and press 'g' (or right-click -> Pick up). "
        };
        worked_example = format!("{prefix}{worked_example}");
    }
    let window_guide = if active && !completed {
        resolve_window_guide(ch, step_idx, pickup_hint_is_chest)
    } else {
        None
    };
    TutorialUiSnapshot {
        active,
        academy_mode,
        chapter: ch,
        chapter_title,
        completed,
        can_continue_sandbox: info.can_continue_sandbox,
        safe_practice,
        step_index: step_idx.unwrap_or(step_total),
        step_total,
        step_title,
        objective,
        worked_example,
        target_tile,
        target_tile_label,
        target_hud_action,
        window_guide,
    }
}

fn resolve_window_guide(
    ch: u8,
    step: Option<usize>,
    pickup_hint_is_chest: Option<bool>,
) -> Option<TutorialWindowGuide> {
    if pickup_hint_is_chest == Some(true) {
        return Some(TutorialWindowGuide {
            window_id: "inventory".to_string(),
            tab_id: String::new(),
            control_id: "act:chest_take_all".to_string(),
            callout_text: "Take All or <- to loot".to_string(),
        });
    }
    if pickup_hint_is_chest == Some(false) {
        return None;
    }
    let (win, tab, ctrl, text) = match (ch, step) {
        (1, Some(4)) => ("inventory", "all", "item:spirit_iron_jian|item:minor_healing_pill|item:qi_gathering_pill", "Select & Use/Equip loot"),
        (2, Some(1)) => ("inventory", "pills", "item:meridian_mending_pill|item:azure_cloud_manual", "Select pill/manual -> Use"),
        (2, Some(3)) => ("cultivation", "qi", "btn:breakthrough", "Click Attempt Breakthrough"),
        (3, Some(2)) => ("crafting", "all", "recipe:saw_timber_plank", "Select Planks -> Craft"),
        (3, Some(3)) => ("crafting", "bags_kits", "recipe:craft_carved_bed_kit", "Select Bed Kit -> Craft"),
        (3, Some(4)) => ("crafting", "alchemy", "btn:craft_1|btn:natal_fabao", "Brew a Pill / Alchemy"),
        (4, Some(3)) => ("architect", "", "btn:dongfu_harvest_vein|btn:architect_build", "Dongfu Dashboard / Build (F9)"),
        (5, Some(0)) => ("profile", "", "btn:probe", "Click Probe Aura (P)"),
        (6, Some(1)) => ("trade", "", "btn:haggle", "Roll Haggle or Settle Cart"),
        (6, Some(2)) => ("inventory", "all", "act:split|act:auto_bag", "Try Split Storage or Auto-Bag"),
        (6, Some(3)) => ("inventory", "mats", "item:spirit_herb_seed", "Select Herb Seed -> Use"),
        (7, Some(1)) => ("jianghu", "almanac", "tab:almanac", "Read Weather & Festival"),
        (8, Some(1)) => ("stance", "", "btn:stance_fierce", "Switch Stance (H)"),
        (9, Some(2)) => ("jianghu", "physician", "btn:acupoint_strike|tab:physician", "Strike Acupoint (Shift+P)"),
        (10, Some(1)) => ("cultivation", "body", "btn:body_feast|btn:body_train", "Feast Meat or Train Body"),
        (10, Some(2)) => ("cultivation", "body", "btn:body_bath", "Click Boiling Blood Bath"),
        (10, Some(3)) => ("cultivation", "soul", "btn:refine_soul", "Click Refine Soul Sense"),
        (11, Some(1)) => ("cultivation", "arts", "btn:assemble_manual|btn:toggle_cult_mode", "Click Assemble 3/3 (or Mode)"),
        (11, Some(2)) => ("cultivation", "qi", "btn:biguan", "Start Biguan Seclusion"),
        (11, Some(3)) => ("cultivation", "qi", "btn:breakthrough", "Attempt Golden Core!"),
        (12, Some(1)) => ("cultivation", "arts", "tab:arts", "Open Scriptures & Arts"),
        (12, Some(2)) => ("crafting", "", "btn:natal_fabao", "Open Natal Fabao (N)"),
        (13, Some(3)) => ("sect", "sect", "btn:sect_action|tab:sect", "Inspect Peak & Merit Hall"),
        (13, Some(4)) => ("inventory", "all", "item:spirit_array_flag|item:ward_array_flag|item:trap_array_flag", "Select Array Flag -> Use"),
        (14, Some(1)) => ("inventory", "gear", "item:thousand_faces_mask", "Equip Thousand-Faces Mask"),
        (14, Some(3)) => ("inventory", "all", "item:sealing_array_banner", "Select Sealing Banner -> Use"),
        (15, Some(1)) | (15, Some(2)) => ("sect", "sect", "btn:sect_action|tab:sect", "Screen Applicants & Disciples"),
        (15, Some(3)) => ("jianghu", "almanac", "tab:almanac", "Inspect Jianghu Almanac"),
        (16, Some(1)) => ("cultivation", "body", "btn:shatter_ceiling", "Click Shatter Mortal Ceiling"),
        (16, Some(3)) => ("sect", "imperial", "btn:issue_warrant|tab:imperial", "Imperial Court & Warrants"),
        (17, Some(1)) | (17, Some(2)) => ("cultivation", "species", "tab:species", "Open Species & Kin tab"),
        (17, Some(3)) => ("jianghu", "tianji", "tab:tianji", "Open Tianji Scrolls"),
        (18, Some(1)) => ("heaven", "planes", "tab:planes", "Explore Immortal Continents"),
        (18, Some(2)) => ("heaven", "heaven", "btn:faith_decree|btn:peach_banquet|tab:heaven", "Cast Faith Decree / Raid"),
        (18, Some(3)) => ("diyu", "diyu", "btn:diyu_reincarnate|tab:diyu", "Diyu & Past-Life Unlocks"),
        (19, Some(1)) => ("crime", "", "btn:pickpocket_first|btn:plant_first", "Pickpocket or Plant Contraband"),
        (19, Some(2)) => ("jianghu", "nemeses", "btn:interrogate_captive|btn:shackle_captive|tab:nemeses", "Interrogate / Ransom Captive"),
        (19, Some(3)) => ("companions", "", "btn:share_pills|btn:doctrine_first", "Share Pills or Switch Doctrine"),
        (20, Some(1)) => ("jianghu", "clan", "btn:enshrine_tablet|btn:swear_oath|tab:clan", "Swear Oath or Enshrine Tablet"),
        (20, Some(2)) => ("jianghu", "physician", "btn:harvest_organ|btn:graft_organ|btn:raise_thrall|tab:physician", "Harvest Organ / Raise Thrall"),
        (20, Some(3)) => ("jianghu", "almanac", "btn:duel_bet_self|btn:gate_challenge|tab:almanac", "Place Duel Wager / Pact"),
        _ => return None,
    };
    Some(TutorialWindowGuide {
        window_id: win.to_string(),
        tab_id: tab.to_string(),
        control_id: ctrl.to_string(),
        callout_text: text.to_string(),
    })
}

fn spawn_tutorial_mentor(
    sim: &mut Simulation,
    creature_id: &str,
    name: &str,
    sprite: &str,
    pos: GridPos,
    faction: &str,
) -> Option<Entity> {
    let cid = if sim.content().creatures.contains_key(creature_id) {
        creature_id
    } else if sim.content().creatures.contains_key("village_elder") {
        "village_elder"
    } else {
        return None;
    };
    let e = sim.spawn_creature(cid, pos, false).ok()?;
    let mut em = sim.world_mut().entity_mut(e);
    em.remove::<HostileAi>();
    em.insert((
        DisplayName(name.to_string()),
        ProperName,
        Faction(faction.to_string()),
        NeutralAi,
        Home(pos),
    ));
    if let Some(mut app) = em.get_mut::<Appearance>() {
        app.sprite = Some(sprite.to_string());
    }
    Some(e)
}

fn clear_non_player_local_entities(sim: &mut Simulation, player: Entity) {
    let keep: Vec<Entity> = {
        let w = sim.world();
        let mut list = vec![player];
        if let Some(inv) = w.get::<Inventory>(player) {
            list.extend(inv.items.iter().copied());
        }
        if let Some(body) = w.get::<Body>(player) {
            list.extend(body.equipped());
        }
        list
    };
    let to_despawn: Vec<Entity> = sim
        .world_mut()
        .query::<(Entity, &StableId)>()
        .iter(sim.world())
        .map(|(e, _)| e)
        .filter(|e| !keep.contains(e))
        .collect();
    for e in to_despawn {
        if sim.world().get_entity(e).is_ok() {
            sim.world_mut().despawn(e);
        }
    }
}

fn apply_tutorial_item_overrides(
    sim: &mut Simulation,
    ie: Entity,
    mat_override: Option<&str>,
    furn_override: Option<&str>,
) {
    if let Some(mut inst) = sim.world_mut().get_mut::<ItemInstance>(ie) {
        if let Some(m) = mat_override {
            inst.material_id = Some(m.to_string());
        }
        if let Some(fd) = furn_override {
            inst.furniture_def = Some(fd.to_string());
        }
    }
    if let Some(fd) = furn_override {
        let fname = sim
            .content()
            .furniture
            .get(fd)
            .map_or(fd, |f| f.name.as_str())
            .to_string();
        let mat_label = mat_override
            .and_then(|m| sim.content().materials.get(m))
            .map_or("Wood", |m| m.name.as_str())
            .to_string();
        if let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(ie) {
            dn.0 = format!("{mat_label} {fname} (packed)");
        }
    }
}

fn spawn_tutorial_floor_item(
    sim: &mut Simulation,
    item_id: &str,
    pos: GridPos,
    mat_override: Option<&str>,
    furn_override: Option<&str>,
) -> Option<Entity> {
    if !sim.content().items.contains_key(item_id) {
        return None;
    }
    let ie = sim.spawn_item(item_id, pos).ok()?;
    apply_tutorial_item_overrides(sim, ie, mat_override, furn_override);
    Some(ie)
}

fn spawn_tutorial_supply_chest(
    sim: &mut Simulation,
    pos: GridPos,
    label: &str,
    entries: &[(&str, Option<&str>, Option<&str>)],
) -> Option<Entity> {
    let ce = crate::furniture::spawn_furniture(
        sim.world_mut(),
        "wooden_chest",
        Some("ironwood"),
        pos,
        None,
        false,
        None,
    )?;
    sim.world_mut()
        .entity_mut(ce)
        .insert(DisplayName(label.to_string()));
    if sim.world().get::<Inventory>(ce).is_none() {
        sim.world_mut().entity_mut(ce).insert(Inventory::default());
    }
    for &(item_id, mat_override, furn_override) in entries {
        if !sim.content().items.contains_key(item_id) {
            continue;
        }
        if let Ok(ie) = sim.spawn_item(item_id, pos) {
            apply_tutorial_item_overrides(sim, ie, mat_override, furn_override);
            if let Ok(mut em) = sim.world_mut().get_entity_mut(ie) {
                em.remove::<GridPos>();
            }
            if let Some(mut cinv) = sim.world_mut().get_mut::<Inventory>(ce) {
                cinv.items.push(ie);
            }
        }
    }
    Some(ce)
}

fn reset_academy_room(sim: &mut Simulation, player: Entity, title: &str, map: TileMap, player_pos: GridPos) {
    clear_non_player_local_entities(sim, player);
    let w = sim.world_mut();
    w.insert_resource(ActiveBiome("river_village".to_string()));
    w.insert_resource(ZoneName(title.to_string()));
    w.insert_resource(Dungeon::default());
    w.resource_mut::<Dungeon>().zone_names = vec![title.to_string()];
    w.insert_resource(map.clone());
    w.insert_resource(SurfaceMap::default());
    w.resource_mut::<PlayerVision>().explored = TileSet::for_map(&map);
    w.resource_mut::<WorldState>().in_overworld_map = false;
    if let Some(mut wd) = w.get_resource_mut::<crate::world_depth::WorldDepthState>() {
        wd.weather_override = None;
    }
    if let Some(mut fs) = w.get_resource_mut::<crate::festivals::FestivalState>() {
        fs.festival_override = None;
    }
    if let Some(mut gp) = w.get_mut::<GridPos>(player) {
        *gp = player_pos;
    }
    if let Some(mut travel) = w.get_mut::<AutoTravel>(player) {
        travel.0 = None;
    }
    w.entity_mut(player).remove::<Meditating>();
}

fn ensure_nearby_cavern_stairs(sim: &mut Simulation, ppos: GridPos, avoid: &[GridPos]) -> Option<GridPos> {
    if sim.world().resource::<Dungeon>().floor != 0 {
        return None;
    }
    {
        let mut dungeon = sim.world_mut().resource_mut::<Dungeon>();
        if dungeon.biomes.len() < 2 {
            dungeon.biomes.push("weeping_jade_caverns".to_string());
            dungeon.zone_names.push("Weeping Jade Caverns".to_string());
        }
        dungeon.total = dungeon.biomes.len().min(u8::MAX as usize) as u8;
    }
    let (w, h) = {
        let m = sim.tile_map();
        (m.width(), m.height())
    };
    let existing_near = sim
        .tile_map()
        .find(Tile::StairsDown)
        .filter(|&sp| sp.chebyshev(ppos) <= 8 && sim.tile_map().find_path(ppos, sp, |_| false).is_some());
    let stairs_pos = if let Some(sp) = existing_near {
        sp
    } else {
        let occupied_furn: std::collections::BTreeSet<GridPos> = sim
            .world_mut()
            .query_filtered::<&GridPos, With<PlacedFurniture>>()
            .iter(sim.world())
            .copied()
            .collect();
        let occupied_creats: std::collections::BTreeSet<GridPos> = sim
            .world_mut()
            .query_filtered::<&GridPos, With<CreatureKind>>()
            .iter(sim.world())
            .copied()
            .collect();
        let mut candidates: Vec<(i32, GridPos)> = Vec::new();
        for dy in -7..=7 {
            for dx in -7..=7 {
                let cand = GridPos::new(ppos.x + dx, ppos.y + dy);
                let dist = cand.chebyshev(ppos);
                if !(4..=7).contains(&dist)
                    || cand.x < 2
                    || cand.y < 2
                    || cand.x >= w - 2
                    || cand.y >= h - 2
                    || avoid.contains(&cand)
                    || occupied_furn.contains(&cand)
                    || occupied_creats.contains(&cand)
                {
                    continue;
                }
                let t = sim.tile_map().get(cand);
                if !t.is_walkable()
                    || t.is_water()
                    || matches!(t, Tile::Wall | Tile::Window | Tile::TimberFence)
                {
                    continue;
                }
                if sim.tile_map().find_path(ppos, cand, |_| false).is_some() {
                    let bias = if dx > 0 { 0 } else { 20 } + dy.abs() * 2 + (dist - 5).abs();
                    candidates.push((bias, cand));
                }
            }
        }
        candidates.sort_by_key(|(b, p)| (*b, p.y, p.x));
        if let Some((_, best)) = candidates.first().copied() {
            best
        } else {
            let fallback = GridPos::new((ppos.x + 5).clamp(2, w - 3), ppos.y.clamp(2, h - 3));
            let mut m = sim.world_mut().resource_mut::<TileMap>();
            let (x0, x1) = (ppos.x.min(fallback.x), ppos.x.max(fallback.x));
            for x in x0..=x1 {
                let gp = GridPos::new(x, ppos.y);
                if gp != ppos {
                    m.set(gp, Tile::PavedRoad);
                }
            }
            let (y0, y1) = (ppos.y.min(fallback.y), ppos.y.max(fallback.y));
            for y in y0..=y1 {
                m.set(GridPos::new(fallback.x, y), Tile::PavedRoad);
            }
            fallback
        }
    };
    {
        let mut m = sim.world_mut().resource_mut::<TileMap>();
        for y in 0..h {
            for x in 0..w {
                let gp = GridPos::new(x, y);
                if gp != stairs_pos && m.get(gp) == Tile::StairsDown {
                    m.set(gp, Tile::Floor);
                }
            }
        }
        m.set(stairs_pos, Tile::StairsDown);
    }
    let blocking_furn: Vec<Entity> = sim
        .world_mut()
        .query_filtered::<(Entity, &GridPos), With<PlacedFurniture>>()
        .iter(sim.world())
        .filter(|(_, gp)| **gp == stairs_pos)
        .map(|(e, _)| e)
        .collect();
    for fe in blocking_furn {
        if sim.world().get_entity(fe).is_ok() {
            sim.world_mut().despawn(fe);
        }
    }
    let path = sim
        .tile_map()
        .find_path(ppos, stairs_pos, |_| false)
        .unwrap_or_default();
    let mut pv = sim.world_mut().resource_mut::<PlayerVision>();
    let reveal_disc = |pv: &mut PlayerVision, center: GridPos, r: i32| {
        for dy in -r..=r {
            for dx in -r..=r {
                let gp = GridPos::new(center.x + dx, center.y + dy);
                if gp.x >= 0 && gp.y >= 0 && gp.x < w && gp.y < h {
                    pv.explored.insert(gp);
                }
            }
        }
    };
    reveal_disc(&mut pv, ppos, 8);
    reveal_disc(&mut pv, stairs_pos, 3);
    for gp in path {
        reveal_disc(&mut pv, gp, 1);
    }
    Some(stairs_pos)
}

/// Set up the live in-run Guided Journey (non-academy mode) without overwriting the scenario's biome, species, or gear.
pub fn setup_live_guided_tutorial(sim: &mut Simulation, spec: &crate::sim::CharacterSpec) {
    {
        let tut = sim.world().resource::<TutorialState>();
        if !tut.active || tut.academy_mode {
            return;
        }
    }
    {
        let mut tut = sim.world_mut().resource_mut::<TutorialState>();
        tut.chapter = 1;
        tut.academy_mode = false;
        tut.safe_practice = spec.tutorial_safe_practice.unwrap_or(false);
    }
    let ppos = sim.player_pos().unwrap_or(GridPos::new(10, 10));
    let mut avoid: Vec<GridPos> = Vec::new();
    let guide_pos = if let Some((ep, _)) = find_nearest_npc_matching(sim.world_mut(), ppos, false, Some("elder"))
        .filter(|(p, _)| p.chebyshev(ppos) <= 12)
        .or_else(|| find_nearest_npc_matching(sim.world_mut(), ppos, false, None).filter(|(p, _)| p.chebyshev(ppos) <= 12))
    {
        avoid.push(ep);
        ep
    } else {
        let spot = Direction::ALL
            .into_iter()
            .map(|d| GridPos::new(ppos.x + d.delta().0 * 2, ppos.y + d.delta().1 * 2))
            .find(|&p| sim.tile_map().is_walkable(p))
            .unwrap_or_else(|| {
                Direction::ALL
                    .into_iter()
                    .map(|d| ppos.step(d))
                    .find(|&p| sim.tile_map().is_walkable(p))
                    .unwrap_or(ppos)
            });
        let _ = spawn_tutorial_mentor(sim, "village_elder", "Guide Elder Song", "village_elder", spot, "willow_ford");
        avoid.push(spot);
        spot
    };

    let has_near_item = find_nearest_ground_item(sim.world_mut(), ppos)
        .is_some_and(|(ip, _)| ip.chebyshev(ppos) <= 8);
    let mut pill_pos = guide_pos;
    if !has_near_item {
        pill_pos = Direction::ALL
            .into_iter()
            .map(|d| guide_pos.step(d))
            .find(|&p| p != ppos && sim.tile_map().is_walkable(p))
            .unwrap_or(guide_pos);
        if let Ok(_loot) = sim.spawn_item("minor_healing_pill", pill_pos) {
            avoid.push(pill_pos);
        }
    }
    if spec.scenario.as_deref() == Some("willow_ford_initiate")
        && sim.content().items.contains_key("spirit_iron_jian")
    {
        let curio_pos = Direction::ALL
            .into_iter()
            .map(|d| guide_pos.step(d))
            .find(|&p| p != ppos && p != pill_pos && sim.tile_map().is_walkable(p))
            .unwrap_or(pill_pos);
        if let Ok(blade) = sim.spawn_item("spirit_iron_jian", curio_pos) {
            let curio_seed = sim.seed().wrapping_add(101);
            crate::proc_systems::attach_procedural_curio(
                sim.world_mut(),
                blade,
                curio_seed,
                "Mentor's Starter Relic".to_string(),
            );
            avoid.push(curio_pos);
        }
    }
    let _ = ensure_nearby_cavern_stairs(sim, ppos, &avoid);
    sim.refresh_vision();
}

/// Configure any of the 20 Academy Tutorial Chapters (`1..=20`) deterministically.
pub fn setup_tutorial_chapter(sim: &mut Simulation, chapter: u8, safe_practice: bool) {
    let ch = chapter.clamp(1, 20);
    {
        let mut tut = sim.world_mut().resource_mut::<TutorialState>();
        tut.active = true;
        tut.completed = false;
        tut.completed_mask = 0;
        tut.chapter = ch;
        tut.academy_mode = true;
        tut.safe_practice = safe_practice;
        tut.milestone_flags = 0;
    }
    let Some(player) = sim.player() else { return };

    match ch {
        1 => {
            let ppos = sim.player_pos().unwrap_or(GridPos::new(10, 10));
            let elder_pos = Direction::ALL
                .into_iter()
                .map(|d| GridPos::new(ppos.x + d.delta().0 * 2, ppos.y + d.delta().1 * 2))
                .find(|&p| sim.tile_map().is_walkable(p))
                .unwrap_or_else(|| {
                    Direction::ALL
                        .into_iter()
                        .map(|d| ppos.step(d))
                        .find(|&p| sim.tile_map().is_walkable(p))
                        .unwrap_or(ppos)
                });
            // Ensure a clearly labeled Mentor Elder stands nearby cleanly.
            let _ = spawn_tutorial_mentor(sim, "village_elder", "Mentor Elder Song", "village_elder", elder_pos, "willow_ford");
            let pill_pos = Direction::ALL
                .into_iter()
                .map(|d| elder_pos.step(d))
                .find(|&p| p != ppos && sim.tile_map().is_walkable(p))
                .unwrap_or(elder_pos);
            if let Ok(loot) = sim.spawn_item("minor_healing_pill", pill_pos) {
                let _ = loot;
            }
            let curio_pos = Direction::ALL
                .into_iter()
                .map(|d| elder_pos.step(d))
                .find(|&p| p != ppos && p != pill_pos && sim.tile_map().is_walkable(p))
                .unwrap_or(pill_pos);
            if sim.content().items.contains_key("spirit_iron_jian")
                && let Ok(blade) = sim.spawn_item("spirit_iron_jian", curio_pos)
            {
                let curio_seed = sim.seed().wrapping_add(101);
                crate::proc_systems::attach_procedural_curio(
                    sim.world_mut(),
                    blade,
                    curio_seed,
                    "Mentor's Starter Relic".to_string(),
                );
            }
            // Guarantee a real, nearby, explored, reachable '>' Cavern Stairs on Floor 0.
            let _ = ensure_nearby_cavern_stairs(sim, ppos, &[elder_pos, pill_pos, curio_pos]);
        }
        2 => {
            let mut map = TileMap::new(28, 18, Tile::Wall);
            for y in 2..16 {
                for x in 2..26 {
                    map.set(GridPos::new(x, y), Tile::Floor);
                }
            }
            // Left Spirit-Vein Sanctuary chamber (walls around x: 3..=11, y: 4..=13)
            for x in 3..=11 {
                map.set(GridPos::new(x, 4), Tile::Wall);
                map.set(GridPos::new(x, 13), Tile::Wall);
            }
            for y in 4..=13 {
                map.set(GridPos::new(3, y), Tile::Wall);
                map.set(GridPos::new(11, y), Tile::Wall);
            }
            for y in 5..=12 {
                for x in 4..=10 {
                    map.set(GridPos::new(x, y), Tile::JadeFloor);
                }
            }
            map.set(GridPos::new(7, 13), Tile::WoodFloor);
            map.set(GridPos::new(7, 4), Tile::Window);

            // Right Barren Stone Comparison chamber (walls around x: 17..=25, y: 4..=13)
            for x in 17..=25 {
                map.set(GridPos::new(x, 4), Tile::Wall);
                map.set(GridPos::new(x, 13), Tile::Wall);
            }
            for y in 4..=13 {
                map.set(GridPos::new(17, y), Tile::Wall);
                map.set(GridPos::new(25, y), Tile::Wall);
            }
            map.set(GridPos::new(21, 13), Tile::WoodFloor);
            map.set(GridPos::new(21, 4), Tile::Window);

            reset_academy_room(sim, player, "Academy Ch.2: Spirit-Vein & Tribulation Grotto", map, GridPos::new(14, 11));
            {
                let mut sm = sim.world_mut().resource_mut::<SurfaceMap>();
                sm.0.insert(GridPos::new(6, 8), SurfaceCell { kind: SurfaceKind::SpiritVein, ttl: None });
                sm.0.insert(GridPos::new(7, 8), SurfaceCell { kind: SurfaceKind::SpiritVein, ttl: None });
            }
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "wooden_door", Some("wood"), GridPos::new(7, 13), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "wooden_door", Some("wood"), GridPos::new(21, 13), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "jade_meditation_bed", Some("spirit_jade"), GridPos::new(5, 6), None, false, None);
            spawn_tutorial_mentor(sim, "village_elder", "Mentor Elder Qingxuan", "village_elder", GridPos::new(14, 9), "willow_ford");

            // Prime Qi Condensation peak bottleneck + one blocked meridian + study pills & sutra
            let (last_stage, prog_req) = sim
                .content()
                .realms
                .get("qi_condensation")
                .map_or((8, 90), |r| (r.last_stage(), r.progress_per_stage));
            if let Some(mut cult) = sim.world_mut().get_mut::<Cultivation>(player) {
                cult.realm = "qi_condensation".to_string();
                if cult.method.as_deref().is_none_or(|m| m == "rustic_breathing") {
                    cult.method = Some("weeping_jade_sutra".to_string());
                }
                cult.stage = last_stage;
                cult.progress = prog_req.saturating_sub(4);
                cult.breakthrough_aid = 55;
            }
            let _ = crate::meridians::injure_random_meridian(sim.world_mut(), player);
            crate::cultivation::recompute_stats(sim.world_mut(), player);
            if let Some(mut qi) = sim.world_mut().get_mut::<Qi>(player) {
                qi.current = qi.max;
            }
            spawn_tutorial_floor_item(sim, "meridian_mending_pill", GridPos::new(13, 10), None, None);
            spawn_tutorial_floor_item(sim, "azure_cloud_manual", GridPos::new(15, 10), None, None);
            spawn_tutorial_floor_item(sim, "qi_gathering_pill", GridPos::new(13, 8), None, None);
            spawn_tutorial_floor_item(sim, "tribulation_ward_jade", GridPos::new(15, 8), None, None);
        }
        3 => {
            let mut map = TileMap::new(30, 18, Tile::Wall);
            for y in 2..16 {
                for x in 2..28 {
                    map.set(GridPos::new(x, y), Tile::Floor);
                }
            }
            // East Alchemical Comparison Hall (x: 18..=27, y: 4..=13)
            for x in 18..=27 {
                map.set(GridPos::new(x, 4), Tile::Wall);
                map.set(GridPos::new(x, 13), Tile::Wall);
            }
            for y in 4..=13 {
                map.set(GridPos::new(18, y), Tile::Wall);
                map.set(GridPos::new(27, y), Tile::Wall);
            }
            for y in 5..=12 {
                for x in 19..=22 {
                    map.set(GridPos::new(x, y), Tile::JadeFloor);
                }
                for x in 23..=26 {
                    map.set(GridPos::new(x, y), Tile::WoodFloor);
                }
            }
            map.set(GridPos::new(18, 9), Tile::JadeFloor);
            map.set(GridPos::new(25, 4), Tile::Floor); // Visual exploded wall gap!

            reset_academy_room(sim, player, "Academy Ch.3: Two-Stage Workshop & Pill Cauldrons", map, GridPos::new(12, 9));
            let _ = crate::furniture::spawn_harvest_node(sim.world_mut(), "timber_tree", "ironwood", "raw_timber_log", 3, GridPos::new(5, 6));
            let _ = crate::furniture::spawn_harvest_node(sim.world_mut(), "ore_vein", "star_iron", "spirit_iron_ore", 3, GridPos::new(5, 9));
            let _ = crate::furniture::spawn_harvest_node(sim.world_mut(), "herb_patch", "wood", "blood_ginseng", 3, GridPos::new(5, 12));
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "sawhorse_bench", Some("wood"), GridPos::new(9, 6), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "carpentry_bench", Some("ironwood"), GridPos::new(9, 8), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "spirit_loom", Some("wood"), GridPos::new(9, 10), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "smithing_anvil", Some("iron"), GridPos::new(9, 12), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "alchemy_tripod", Some("bronze"), GridPos::new(21, 7), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "alchemy_tripod", Some("bronze"), GridPos::new(25, 7), None, false, None);
            {
                let mut sm = sim.world_mut().resource_mut::<SurfaceMap>();
                sm.0.insert(GridPos::new(25, 6), SurfaceCell { kind: SurfaceKind::Fire, ttl: None });
                sm.0.insert(GridPos::new(26, 7), SurfaceCell { kind: SurfaceKind::Fire, ttl: None });
            }
            spawn_tutorial_mentor(sim, "village_elder", "Mentor Master Lu", "village_elder", GridPos::new(14, 9), "willow_ford");
            if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
                w.copper = w.copper.max(80);
            }
            spawn_tutorial_supply_chest(
                sim,
                GridPos::new(14, 10),
                "Workshop Supply Chest",
                &[
                    ("cloth_bolt", None, None),
                    ("cloth_bolt", None, None),
                    ("raw_spirit_silk", None, None),
                    ("blood_ginseng", None, None),
                    ("blood_ginseng", None, None),
                    ("lingzhi", None, None),
                    ("beast_core", None, None),
                ],
            );
        }
        4 => {
            let mut map = TileMap::new(32, 18, Tile::Wall);
            for y in 2..16 {
                for x in 2..30 {
                    map.set(GridPos::new(x, y), Tile::Floor);
                }
            }
            // Left Supreme Grotto-Heaven Chamber (walls x: 3..=11, y: 3..=10)
            for x in 3..=11 {
                map.set(GridPos::new(x, 3), Tile::Wall);
                map.set(GridPos::new(x, 10), Tile::Wall);
            }
            for y in 3..=10 {
                map.set(GridPos::new(3, y), Tile::Wall);
                map.set(GridPos::new(11, y), Tile::Wall);
            }
            for y in 4..=9 {
                for x in 4..=10 {
                    map.set(GridPos::new(x, y), Tile::JadeFloor);
                }
            }
            map.set(GridPos::new(7, 10), Tile::WoodFloor);
            map.set(GridPos::new(7, 3), Tile::Window);

            // Right Baleful Yin Lair Clash Chamber (walls x: 19..=27, y: 3..=10)
            for x in 19..=27 {
                map.set(GridPos::new(x, 3), Tile::Wall);
                map.set(GridPos::new(x, 10), Tile::Wall);
            }
            for y in 3..=10 {
                map.set(GridPos::new(19, y), Tile::Wall);
                map.set(GridPos::new(27, y), Tile::Wall);
            }
            for y in 4..=9 {
                for x in 20..=26 {
                    map.set(GridPos::new(x, y), Tile::WoodFloor);
                }
            }
            map.set(GridPos::new(22, 7), Tile::Floor);
            map.set(GridPos::new(23, 10), Tile::WoodFloor);
            map.set(GridPos::new(23, 3), Tile::Window);

            reset_academy_room(sim, player, "Academy Ch.4: Side-by-Side Feng Shui & Dongfu Chambers", map, GridPos::new(15, 14));
            {
                let mut sm = sim.world_mut().resource_mut::<SurfaceMap>();
                sm.0.insert(GridPos::new(7, 7), SurfaceCell { kind: SurfaceKind::SpiritVein, ttl: None });
            }
            // Left: Auspicious chamber
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "wooden_door", Some("wood"), GridPos::new(7, 10), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "dao_bookshelf", Some("ironwood"), GridPos::new(5, 5), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "jade_meditation_bed", Some("spirit_jade"), GridPos::new(9, 5), None, false, None);
            // Right: Overcome Fire+Water clash chamber (player can pack/dismantle either fixture cleanly!)
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "wooden_door", Some("wood"), GridPos::new(23, 10), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "smelting_furnace", Some("basalt"), GridPos::new(22, 7), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "medicinal_bath_tub", Some("wood"), GridPos::new(24, 7), None, false, None);

            spawn_tutorial_mentor(sim, "village_elder", "Mentor Geomancer Lin", "village_elder", GridPos::new(15, 12), "willow_ford");
            spawn_tutorial_floor_item(sim, "furniture_kit", GridPos::new(14, 12), Some("bamboo"), Some("tea_table"));
            spawn_tutorial_supply_chest(
                sim,
                GridPos::new(16, 12),
                "Dongfu Builder's Chest",
                &[
                    ("timber_plank", Some("ironwood"), None),
                    ("timber_plank", Some("ironwood"), None),
                    ("timber_plank", Some("ironwood"), None),
                    ("cut_stone_block", Some("ironwood"), None),
                    ("cut_stone_block", Some("ironwood"), None),
                ],
            );
        }
        5 => {
            let mut map = TileMap::new(30, 18, Tile::Wall);
            for y in 2..16 {
                for x in 2..28 {
                    map.set(GridPos::new(x, y), Tile::PavedRoad);
                }
            }
            for y in 4..14 {
                for x in 8..22 {
                    map.set(GridPos::new(x, y), Tile::WoodFloor);
                }
            }
            reset_academy_room(sim, player, "Academy Ch.5: Jianghu Envoy & Atlas Pavilion", map, GridPos::new(13, 11));
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "tea_table", Some("bamboo"), GridPos::new(15, 7), None, false, None);
            if let Some(envoy) = spawn_tutorial_mentor(sim, "sect_recruiter", "Mentor Envoy Su", "sect_disciple", GridPos::new(13, 9), "azure_cloud_sect")
                && let Some(esid) = sim.world().get::<StableId>(envoy).map(|s| s.0)
            {
                let (sid, sname, sx, sy) = sim
                    .world_state()
                    .sites
                    .iter()
                    .find(|s| s.faction == "azure_cloud_sect")
                    .map_or((0, "Azure Cloud Sect".to_string(), 21, 20), |s| (s.id, s.name.clone(), s.x, s.y));
                sim.world_mut().resource_mut::<crate::sect_politics::SectPoliticsState>().recruiter_leads.insert(
                    esid,
                    crate::sect_trials::TownRecruiterLead {
                        faction_id: "azure_cloud_sect".to_string(),
                        sect_name: sname,
                        site_id: sid,
                        x: sx,
                        y: sy,
                    },
                );
            }
            if let Some(stranger) = spawn_tutorial_mentor(sim, "sect_disciple", "Veiled Sword-Wanderer", "sect_disciple", GridPos::new(17, 9), "jianghu")
                && let Some(mut cult) = sim.world_mut().get_mut::<Cultivation>(stranger)
            {
                cult.realm = "foundation_establishment".to_string();
            }
            spawn_tutorial_floor_item(sim, "aged_spirit_wine", GridPos::new(14, 7), None, None);
            spawn_tutorial_floor_item(sim, "spirit_stone", GridPos::new(16, 7), None, None);
        }
        10 => {
            let mut map = TileMap::new(30, 18, Tile::Wall);
            for y in 2..16 {
                for x in 2..28 {
                    map.set(GridPos::new(x, y), Tile::Floor);
                }
            }
            for y in 3..7 {
                for x in 11..19 {
                    map.set(GridPos::new(x, y), Tile::JadeFloor);
                }
            }
            reset_academy_room(sim, player, "Academy Ch.10: Three Unorthodox Ascension Paths", map, GridPos::new(15, 12));
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "cooking_hearth", Some("sandstone"), GridPos::new(6, 6), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "medicinal_bath_tub", Some("ironwood"), GridPos::new(6, 8), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "weapon_rack", Some("iron"), GridPos::new(14, 4), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "jade_meditation_bed", Some("spirit_jade"), GridPos::new(16, 4), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "ancestral_altar", Some("ironwood"), GridPos::new(24, 7), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "dao_bookshelf", Some("ironwood"), GridPos::new(24, 9), None, false, None);
            spawn_tutorial_mentor(sim, "village_elder", "Mentor Sovereign Wuhen", "village_elder", GridPos::new(15, 9), "willow_ford");
            spawn_tutorial_floor_item(sim, "meat_bun", GridPos::new(14, 10), None, None);
            spawn_tutorial_supply_chest(
                sim,
                GridPos::new(16, 10),
                "Ascension Supply Chest",
                &[
                    ("meat_bun", None, None),
                    ("yao_blood_tub_essence", None, None),
                    ("yao_blood_tub_essence", None, None),
                    ("soul_cleansing_incense", None, None),
                    ("beast_core", None, None),
                    ("spirit_stone", None, None),
                ],
            );
        }
        9 => {
            let mut map = TileMap::new(28, 18, Tile::Wall);
            for y in 2..16 {
                for x in 2..26 {
                    map.set(GridPos::new(x, y), Tile::Floor);
                }
            }
            for y in 5..=12 {
                for x in 4..=10 {
                    map.set(GridPos::new(x, y), Tile::JadeFloor);
                }
                for x in 18..=24 {
                    map.set(GridPos::new(x, y), Tile::WoodFloor);
                }
            }
            reset_academy_room(sim, player, "Academy Ch.9: Five-Element Arena & Physician Hall", map, GridPos::new(14, 12));
            {
                let mut sm = sim.world_mut().resource_mut::<SurfaceMap>();
                for &(px, py) in &[(6, 8), (7, 8), (8, 8), (7, 7), (7, 9)] {
                    sm.0.insert(GridPos::new(px, py), SurfaceCell { kind: SurfaceKind::Water, ttl: None });
                }
                for &(sx, sy) in &[(21, 8), (22, 8), (23, 8), (22, 7), (22, 9)] {
                    sm.0.insert(GridPos::new(sx, sy), SurfaceCell { kind: SurfaceKind::SteamFog, ttl: None });
                }
            }
            spawn_tutorial_mentor(sim, "physician", "Physician Hua", "wandering_physician", GridPos::new(14, 9), "willow_ford");
            if let Ok(dummy) = sim.spawn_creature("bronze_puppet", GridPos::new(7, 8), false) {
                sim.world_mut().entity_mut(dummy).insert(DisplayName("Conductive Sparring Puppet".to_string()));
            }
            if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
                c.realm = "foundation_establishment".to_string();
                c.stage = 0;
            }
            if let Some(mut ts) = sim.world_mut().get_mut::<Techniques>(player) {
                for t in ["thunder_palm", "frost_needle"] {
                    if !ts.0.iter().any(|x| x == t) {
                        ts.0.push(t.to_string());
                    }
                }
            } else {
                sim.world_mut()
                    .entity_mut(player)
                    .insert(Techniques(vec!["thunder_palm".to_string(), "frost_needle".to_string()]));
            }
            crate::cultivation::recompute_stats(sim.world_mut(), player);
            if let Some(mut q) = sim.world_mut().get_mut::<Qi>(player) {
                q.current = q.max;
            }
            spawn_tutorial_floor_item(sim, "minor_healing_pill", GridPos::new(13, 10), None, None);
            spawn_tutorial_floor_item(sim, "meridian_mending_pill", GridPos::new(15, 10), None, None);
            spawn_tutorial_supply_chest(
                sim,
                GridPos::new(14, 8),
                "Physician's Supply Chest",
                &[
                    ("thunder_palm_scroll", None, None),
                    ("frost_needle_scroll", None, None),
                ],
            );
        }
        6 => {
            let mut map = TileMap::new(28, 18, Tile::Wall);
            for y in 2..16 {
                for x in 2..26 {
                    map.set(GridPos::new(x, y), Tile::Floor);
                }
            }
            for y in 6..=11 {
                for x in 19..=24 {
                    map.set(GridPos::new(x, y), Tile::PavedRoad);
                }
            }
            reset_academy_room(sim, player, "Academy Ch.6: Bazaar Stalls, Rings & Spirit Garden", map, GridPos::new(14, 12));
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "market_stall_counter", Some("ironwood"), GridPos::new(11, 9), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "herb_drying_rack", Some("bamboo"), GridPos::new(19, 6), None, false, None);
            spawn_tutorial_mentor(sim, "merchant", "Merchant Shen", "merchant", GridPos::new(11, 8), "emerald_market");
            spawn_tutorial_mentor(sim, "herbalist", "Apothecary Su", "herbalist", GridPos::new(8, 8), "emerald_market");
            spawn_tutorial_mentor(sim, "blacksmith", "Master Smith Tie", "blacksmith", GridPos::new(5, 8), "emerald_market");
            if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
                w.receive_copper_value(120);
                w.add(CurrencyKind::SpiritStone, 3);
            }
            spawn_tutorial_floor_item(sim, "spirit_herb_seed", GridPos::new(19, 8), None, None);
            spawn_tutorial_supply_chest(
                sim,
                GridPos::new(12, 9),
                "Merchant Shen's Supply Chest",
                &[
                    ("cosmos_storage_ring", None, None),
                    ("herb_satchel", None, None),
                    ("jade_pill_gourd", None, None),
                    ("blood_ginseng", None, None),
                    ("blood_ginseng", None, None),
                    ("lingzhi", None, None),
                    ("spirit_herb_seed", None, None),
                ],
            );
            crate::commerce::restock_settlement_merchants(sim.world_mut());
        }
        13 => {
            let mut map = TileMap::new(32, 20, Tile::Wall);
            for y in 2..18 {
                for x in 2..30 {
                    map.set(GridPos::new(x, y), Tile::JadeFloor);
                }
            }
            for x in 2..30 {
                map.set(GridPos::new(x, 16), Tile::PavedRoad);
                map.set(GridPos::new(x, 17), Tile::PavedRoad);
            }
            reset_academy_room(sim, player, "Academy Ch.13: Four-Traditions Sect Trial Plaza", map, GridPos::new(16, 13));
            {
                let mut pol = sim.world_mut().resource_mut::<crate::sect_politics::SectPoliticsState>();
                pol.enrolled_faction = None;
                pol.enrolled_name = "Unaligned".to_string();
                pol.active_trial = None;
                pol.examiner_factions.clear();
            }

            // 1. Orthodox (West): Proctor Xuan + Heart-Mirror + Spirit Pillar + Dormant Sparring Disciple
            if let Some(e) = spawn_tutorial_mentor(sim, "sect_elder", "Proctor Xuan (Orthodox)", "sect_elder", GridPos::new(6, 6), "azure_cloud_sect")
                && let Some(sid) = sim.world().get::<StableId>(e).map(|s| s.0)
            {
                sim.world_mut().resource_mut::<crate::sect_politics::SectPoliticsState>().examiner_factions.insert(sid, "azure_cloud_sect".to_string());
            }
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "jasper_heart_mirror", Some("spirit_jade"), GridPos::new(4, 9), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "elemental_spirit_pillar", Some("limestone"), GridPos::new(6, 9), None, false, None);
            spawn_tutorial_mentor(sim, "sect_disciple", "Senior Trial Disciple", "sect_disciple", GridPos::new(8, 9), "azure_cloud_sect");

            // 2. Demonic Blood-Pit (Mid-West): Overseer Xue + 2 Dormant Blood-Pit Initiates
            if let Some(e) = spawn_tutorial_mentor(sim, "bandit_chief", "Overseer Xue (Black Wind)", "bandit_chief", GridPos::new(13, 6), "black_wind_bandits")
                && let Some(sid) = sim.world().get::<StableId>(e).map(|s| s.0)
            {
                sim.world_mut().resource_mut::<crate::sect_politics::SectPoliticsState>().examiner_factions.insert(sid, "black_wind_bandits".to_string());
            }
            spawn_tutorial_mentor(sim, "jackal_bandit", "Blood-Pit Initiate #1", "jackal_bandit", GridPos::new(12, 9), "black_wind_bandits");
            spawn_tutorial_mentor(sim, "jackal_bandit", "Blood-Pit Initiate #2", "jackal_bandit", GridPos::new(14, 9), "black_wind_bandits");

            // 3. Monastic (Mid-East): Preceptor Abbot + Lotus Basin + Incense Brazier + Arhat Trial Monk
            if let Some(e) = spawn_tutorial_mentor(sim, "monastic_abbot", "Preceptor Abbot (Golden Bell)", "monastic_monk", GridPos::new(20, 6), "golden_bell_monastery")
                && let Some(sid) = sim.world().get::<StableId>(e).map(|s| s.0)
            {
                sim.world_mut().resource_mut::<crate::sect_politics::SectPoliticsState>().examiner_factions.insert(sid, "golden_bell_monastery".to_string());
            }
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "lotus_ablution_basin", Some("bronze"), GridPos::new(18, 9), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "ordination_incense_brazier", Some("bronze"), GridPos::new(20, 9), None, false, None);
            spawn_tutorial_mentor(sim, "monastic_disciple", "Arhat Trial Monk", "monastic_disciple", GridPos::new(22, 9), "golden_bell_monastery");

            // 4. Beggars' Sect (East): Elder Nine-Knot + 2 Passersby
            if let Some(e) = spawn_tutorial_mentor(sim, "vagrant_beggar_elder", "Elder Nine-Knot (Gaibang)", "beggar_gaibang", GridPos::new(26, 6), "beggars_sect")
                && let Some(sid) = sim.world().get::<StableId>(e).map(|s| s.0)
            {
                sim.world_mut().resource_mut::<crate::sect_politics::SectPoliticsState>().examiner_factions.insert(sid, "beggars_sect".to_string());
            }
            spawn_tutorial_mentor(sim, "villager", "Market Passerby #1", "villager", GridPos::new(25, 9), "villagers");
            spawn_tutorial_mentor(sim, "villager", "Market Passerby #2", "villager", GridPos::new(27, 9), "villagers");

            if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
                c.realm = "qi_condensation".to_string();
                c.stage = 3;
            }
            crate::cultivation::recompute_stats(sim.world_mut(), player);
            if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
                w.receive_copper_value(120);
                w.add(CurrencyKind::SpiritStone, 4);
            }
            spawn_tutorial_floor_item(sim, "spirit_array_flag", GridPos::new(15, 15), None, None);
            spawn_tutorial_supply_chest(
                sim,
                GridPos::new(17, 15),
                "Gate Quartermaster Chest",
                &[
                    ("ward_array_flag", None, None),
                    ("trap_array_flag", None, None),
                    ("spirit_stone", None, None),
                ],
            );
        }
        12 => {
            let mut map = TileMap::new(28, 18, Tile::Wall);
            for y in 2..16 {
                for x in 2..26 {
                    map.set(GridPos::new(x, y), Tile::Floor);
                }
            }
            for y in 5..=11 {
                for x in 5..=11 {
                    map.set(GridPos::new(x, y), Tile::JadeFloor);
                }
            }
            reset_academy_room(sim, player, "Academy Ch.12: Scripture Stele, Fabao & Pill Hall", map, GridPos::new(14, 12));
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "alchemy_tripod", Some("bronze"), GridPos::new(22, 8), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "dao_bookshelf", Some("ironwood"), GridPos::new(6, 5), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "smithing_anvil", Some("iron"), GridPos::new(22, 11), None, false, None);
            spawn_tutorial_mentor(sim, "sect_elder", "Sword-Sage Yan", "sect_elder", GridPos::new(14, 9), "azure_cloud_sect");
            if let Ok(stele) = sim.spawn_item("sword_scar_stele", GridPos::new(8, 7)) {
                let _ = stele;
            }
            if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
                c.realm = "foundation_establishment".to_string();
                c.stage = 0;
            }
            crate::cultivation::recompute_stats(sim.world_mut(), player);
            spawn_tutorial_floor_item(sim, "spirit_iron_jian", GridPos::new(9, 7), None, None);
            spawn_tutorial_supply_chest(
                sim,
                GridPos::new(15, 10),
                "Scripture & Pill Chest",
                &[
                    ("blood_ginseng", None, None),
                    ("frost_lotus", None, None),
                    ("lingzhi", None, None),
                    ("beast_core", None, None),
                    ("mid_spirit_stone", None, None),
                    ("spirit_stone", None, None),
                ],
            );
        }
        14 => {
            let mut map = TileMap::new(28, 18, Tile::Wall);
            for y in 2..16 {
                for x in 2..26 {
                    map.set(GridPos::new(x, y), Tile::Floor);
                }
            }
            for y in 5..=12 {
                for x in 16..=24 {
                    map.set(GridPos::new(x, y), Tile::PavedRoad);
                }
            }
            reset_academy_room(sim, player, "Academy Ch.14: Shadow Pavilion & Night Bazaar", map, GridPos::new(14, 12));
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "market_stall_counter", Some("basalt"), GridPos::new(19, 10), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "auction_velvet_curtain", Some("cloth"), GridPos::new(22, 8), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "weiqi_stone_board", Some("limestone"), GridPos::new(6, 11), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "guqin_zither_stand", Some("ironwood"), GridPos::new(8, 11), None, false, None);
            let elder_qi_opt = spawn_tutorial_mentor(sim, "vagrant_beggar_elder", "Nine-Knot Elder Qi", "beggar_gaibang", GridPos::new(11, 9), "beggars_sect");
            if let Some(eq_e) = elder_qi_opt
                && let Some(eq_sid) = sim.world().get::<StableId>(eq_e).map(|s| s.0)
            {
                crate::jianghu_code::record_life_debt(
                    sim.world_mut(),
                    eq_sid,
                    "Nine-Knot Elder Qi".to_string(),
                    "beggars_sect".to_string(),
                    "Shielded his secret pouch from city guards during the Night Bazaar raid.".to_string(),
                );
            }
            spawn_tutorial_mentor(sim, "shadow_broker", "Veiled Shadow Broker", "shadow_broker", GridPos::new(19, 9), "emerald_market");
            spawn_tutorial_mentor(sim, "innkeeper", "Nighthost Zhou", "tavern_innkeeper", GridPos::new(6, 8), "willow_ford");
            // Ensure Ch. 14 starts after dusk so the nocturnal Ghost Market is immediately open.
            sim.world_mut().resource_mut::<GameTime>().ticks = crate::systems::TICKS_PER_DAY - 200;
            if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
                w.receive_copper_value(180);
                w.add(CurrencyKind::SpiritStone, 15);
                w.add(CurrencyKind::MidSpiritStone, 5);
            }
            spawn_tutorial_floor_item(sim, "thousand_faces_mask", GridPos::new(10, 10), None, None);
            spawn_tutorial_floor_item(sim, "sealing_array_banner", GridPos::new(14, 11), None, None);
            spawn_tutorial_supply_chest(
                sim,
                GridPos::new(12, 10),
                "Night Bazaar Supply Chest",
                &[
                    ("meridian_sealing_chains", None, None),
                    ("aged_spirit_wine", None, None),
                ],
            );
            crate::commerce::restock_settlement_merchants(sim.world_mut());
        }
        16 => {
            let mut map = TileMap::new(28, 18, Tile::Wall);
            for y in 2..16 {
                for x in 2..26 {
                    map.set(GridPos::new(x, y), Tile::JadeFloor);
                }
            }
            reset_academy_room(sim, player, "Academy Ch.16: Sovereign Body-God & Imperial Gate", map, GridPos::new(14, 12));
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "stone_training_lock", Some("iron"), GridPos::new(8, 8), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "ancestral_altar", Some("ironwood"), GridPos::new(6, 6), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "stone_guardian_lion", Some("limestone"), GridPos::new(11, 5), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "stone_guardian_lion", Some("limestone"), GridPos::new(17, 5), None, false, None);
            spawn_tutorial_mentor(sim, "monastic_abbot", "Abbot Vajra-Fist", "monastic_monk", GridPos::new(14, 9), "golden_bell_monastery");
            if let Ok(dummy) = sim.spawn_creature("bronze_puppet", GridPos::new(21, 9), false) {
                sim.world_mut().entity_mut(dummy).insert(DisplayName("Limit-Break Sparring Puppet".to_string()));
            }
            // Seed as Rootless Shatter-Void Body God (Tier 9) ready to shatter into Unbound Flesh I!
            if let Some(mut sr) = sim.world_mut().get_mut::<SpiritRoot>(player) {
                sr.0 = "no_root".to_string();
            } else {
                sim.world_mut().entity_mut(player).insert(SpiritRoot("no_root".to_string()));
            }
            if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
                c.realm = "body_tempering".to_string();
                c.stage = 8;
                c.progress = 999;
            }
            if let Some(mut ts) = sim.world_mut().get_mut::<Techniques>(player) {
                for t in ["star_plucking_suplex", "indestructible_vajra_bell"] {
                    if !ts.0.iter().any(|x| x == t) {
                        ts.0.push(t.to_string());
                    }
                }
            } else {
                sim.world_mut().entity_mut(player).insert(Techniques(vec![
                    "star_plucking_suplex".to_string(),
                    "indestructible_vajra_bell".to_string(),
                ]));
            }
            {
                let mut ap = sim.world_mut().resource_mut::<crate::ascension_paths::AscensionPathsState>();
                ap.tixiu.realm = crate::ascension_paths::BodyTemperingRealm::ShatterVoidBodyGod;
                ap.tixiu.crucible_progress = 8000;
                ap.tixiu.blood_vitality = ap.tixiu.max_blood_vitality;
            }
            crate::cultivation::recompute_stats(sim.world_mut(), player);
            if let Some(mut h) = sim.world_mut().get_mut::<Health>(player) {
                h.current = h.max;
            }
            if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
                w.receive_copper_value(100);
                w.add(CurrencyKind::SpiritStone, 5);
            }
            spawn_tutorial_floor_item(sim, "black_iron_shackles", GridPos::new(13, 10), None, None);
            spawn_tutorial_supply_chest(
                sim,
                GridPos::new(15, 10),
                "Vajra Armory Chest",
                &[
                    ("beast_core", None, None),
                    ("star_plucking_manual", None, None),
                    ("vajra_bell_manual", None, None),
                    ("yao_blood_tub_essence", None, None),
                    ("ginseng_beast_broth", None, None),
                ],
            );
        }
        15 => {
            let mut map = TileMap::new(28, 18, Tile::Wall);
            for y in 2..16 {
                for x in 2..26 {
                    map.set(GridPos::new(x, y), Tile::Floor);
                }
            }
            for y in 5..=11 {
                for x in 9..=19 {
                    map.set(GridPos::new(x, y), Tile::JadeFloor);
                }
            }
            reset_academy_room(sim, player, "Academy Ch.15: Sect Commander Courtyard", map, GridPos::new(14, 12));
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "spirit_herb_bed", Some("ironwood"), GridPos::new(7, 8), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "alchemy_tripod", Some("bronze"), GridPos::new(21, 8), None, false, None);
            spawn_tutorial_mentor(sim, "sect_disciple", "Junior Steward Mei", "sect_disciple", GridPos::new(14, 9), "azure_cloud_sect");
            let _ = sim.found_sect(Some("Cloudmist Academy Sect".to_string()));
            if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
                w.receive_copper_value(120);
                w.add(CurrencyKind::SpiritStone, 10);
            }
            if let Some(mut st) = sim.world_mut().get_resource_mut::<crate::sect::SectState>() {
                st.spirit_stones = st.spirit_stones.max(60);
                st.herb_stock = st.herb_stock.max(20);
                st.pill_stock = st.pill_stock.max(10);
            }
        }
        17 => {
            let mut map = TileMap::new(28, 18, Tile::Wall);
            for y in 2..16 {
                for x in 2..26 {
                    map.set(GridPos::new(x, y), Tile::Floor);
                }
            }
            for y in 6..=11 {
                for x in 6..=12 {
                    map.set(GridPos::new(x, y), Tile::TallGrass);
                }
            }
            reset_academy_room(sim, player, "Academy Ch.17: Non-Human & Xinmo Sanctuary", map, GridPos::new(14, 12));
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "wayside_shrine", Some("wood"), GridPos::new(8, 8), None, false, None);
            spawn_tutorial_mentor(sim, "village_elder", "Beast-Kin Guide Bai", "village_elder", GridPos::new(14, 9), "beasts");
            if let Ok(foe) = sim.spawn_creature("lantern_moth", GridPos::new(20, 9), false) {
                sim.world_mut().entity_mut(foe).insert((Faction("beasts".to_string()), HostileAi));
            }
            sim.world_mut()
                .entity_mut(player)
                .insert(crate::species::NonHumanState::new(crate::species::PlayableSpecies::SpiritBeast));
            if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
                c.realm = "foundation_establishment".to_string();
                c.stage = 0;
            }
            if let Some(mut q) = sim.world_mut().get_mut::<Qi>(player) {
                q.max = q.max.max(40);
                q.current = q.max;
            }
            spawn_tutorial_floor_item(sim, "silk_face_veil", GridPos::new(13, 10), None, None);
            spawn_tutorial_floor_item(sim, "porcelain_fox_mask", GridPos::new(15, 10), None, None);
        }
        18 => {
            let mut map = TileMap::new(28, 18, Tile::Wall);
            for y in 2..16 {
                for x in 2..26 {
                    map.set(GridPos::new(x, y), Tile::JadeFloor);
                }
            }
            reset_academy_room(sim, player, "Academy Ch.18: Heaven Court & Living Diyu Terrace", map, GridPos::new(14, 12));
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "ancestral_altar", Some("spirit_jade"), GridPos::new(10, 7), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "meng_po_cauldron", Some("iron"), GridPos::new(18, 7), None, false, None);
            spawn_tutorial_mentor(sim, "sect_elder", "Astral Herald Lin", "sect_elder", GridPos::new(14, 9), "empyrean_court");
            if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
                c.realm = "true_immortal".to_string();
                c.stage = 0;
            }
            if let Some(mut im) = sim.world_mut().get_resource_mut::<crate::immortal::ImmortalState>() {
                im.ascended = true;
                im.current_world = "jade_cloud_heaven".to_string();
                im.merit = im.merit.max(100);
            }
            if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
                w.add(CurrencyKind::ImmortalSpiritJade, 10);
                w.add(CurrencyKind::SpiritStone, 10);
            }
            spawn_tutorial_floor_item(sim, "counterfeit_joss_paper", GridPos::new(13, 10), None, None);
            spawn_tutorial_floor_item(sim, "soul_cleansing_incense", GridPos::new(15, 10), None, None);
        }
        7 => {
            let mut map = TileMap::new(28, 18, Tile::Wall);
            for y in 2..16 {
                for x in 2..26 {
                    map.set(GridPos::new(x, y), Tile::Floor);
                }
            }
            // West cozy wooden inn interior (x: 4..=16, y: 5..=13)
            for y in 5..=13 {
                for x in 4..=16 {
                    map.set(GridPos::new(x, y), Tile::WoodFloor);
                }
            }
            // East Festival courtyard (x: 18..=24, y: 5..=13)
            for y in 5..=13 {
                for x in 18..=24 {
                    map.set(GridPos::new(x, y), Tile::PavedRoad);
                }
            }
            reset_academy_room(sim, player, "Academy Ch.7: Rainy Inn & Lantern Festival Courtyard", map, GridPos::new(14, 12));
            {
                let mut wd = sim.world_mut().resource_mut::<crate::world_depth::WorldDepthState>();
                wd.weather_override = Some(crate::world_depth::WeatherKind::Rainstorm);
                wd.weather_override_until_day = 999;
            }
            sim.world_mut().resource_mut::<crate::festivals::FestivalState>().festival_override =
                Some(crate::festivals::FestivalKind::LanternYuanxiao);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "tea_table", Some("bamboo"), GridPos::new(11, 8), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "storyteller_drum_stand", Some("ironwood"), GridPos::new(15, 8), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "sky_lantern_stand", Some("bamboo"), GridPos::new(21, 9), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "street_lantern", None, GridPos::new(19, 6), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "street_lantern", None, GridPos::new(23, 6), None, false, None);
            spawn_tutorial_mentor(sim, "innkeeper", "Storyteller Tea-Master Chen", "tavern_innkeeper", GridPos::new(14, 9), "willow_ford");
            if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
                w.receive_copper_value(80);
                w.add(CurrencyKind::SpiritStone, 2);
            }
            spawn_tutorial_supply_chest(
                sim,
                GridPos::new(12, 10),
                "Innkeeper's Rain-Travel Chest",
                &[
                    ("aged_spirit_wine", None, None),
                    ("aged_spirit_wine", None, None),
                    ("spirit_stone", None, None),
                    ("meat_bun", None, None),
                ],
            );
        }
        8 => {
            let mut map = TileMap::new(28, 18, Tile::Wall);
            for y in 2..16 {
                for x in 2..26 {
                    map.set(GridPos::new(x, y), Tile::Floor);
                }
            }
            // Vaultable West Timber Fence line along x=10 (y: 4..=14) with dry floor on both sides.
            for y in 4..=14 {
                map.set(GridPos::new(10, y), Tile::TimberFence);
            }
            for y in 5..=13 {
                for x in 17..=24 {
                    map.set(GridPos::new(x, y), Tile::JadeFloor);
                }
            }
            reset_academy_room(sim, player, "Academy Ch.8: Sword-Wind Courtyard & Qinggong Fence", map, GridPos::new(14, 12));
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "tea_table", Some("bamboo"), GridPos::new(18, 10), None, false, None);
            spawn_tutorial_mentor(sim, "sect_elder", "Sword-Master Qiu", "sect_elder", GridPos::new(14, 9), "azure_cloud_sect");
            if let Ok(dummy) = sim.spawn_creature("bronze_puppet", GridPos::new(20, 9), false) {
                sim.world_mut().entity_mut(dummy).insert((
                    DisplayName("Stance Sparring Puppet".to_string()),
                    HostileAi,
                ));
            }
            if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
                c.realm = "foundation_establishment".to_string();
                c.stage = 0;
            }
            if let Some(mut ls) = sim.world_mut().get_mut::<crate::skills::LearnedSkills>(player) {
                ls.core.insert(
                    crate::skills::SkillId::Swordplay,
                    crate::skills::SkillProgress { level: 12, xp: 0, hinted: true },
                );
                ls.core.insert(
                    crate::skills::SkillId::QinggongLightness,
                    crate::skills::SkillProgress { level: 10, xp: 0, hinted: true },
                );
            }
            let _ = crate::martial_arts::set_martial_stance(
                sim.world_mut(),
                player,
                crate::martial_arts::MartialStance::Still,
            );
            crate::cultivation::recompute_stats(sim.world_mut(), player);
            if let Some(mut h) = sim.world_mut().get_mut::<Health>(player) {
                h.current = h.max;
            }
            if let Some(mut q) = sim.world_mut().get_mut::<Qi>(player) {
                q.current = q.max;
            }
            spawn_tutorial_floor_item(sim, "spirit_iron_jian", GridPos::new(13, 10), None, None);
            spawn_tutorial_supply_chest(
                sim,
                GridPos::new(15, 10),
                "Sword-Master's Rack Chest",
                &[
                    ("frost_jade_jian", None, None),
                    ("qi_gathering_pill", None, None),
                    ("qi_gathering_pill", None, None),
                    ("minor_healing_pill", None, None),
                ],
            );
        }
        11 => {
            let mut map = TileMap::new(28, 18, Tile::Wall);
            for y in 2..16 {
                for x in 2..26 {
                    map.set(GridPos::new(x, y), Tile::Floor);
                }
            }
            // Left Jade Spirit-Vein Sanctuary chamber (walls x: 3..=11, y: 4..=13)
            for x in 3..=11 {
                map.set(GridPos::new(x, 4), Tile::Wall);
                map.set(GridPos::new(x, 13), Tile::Wall);
            }
            for y in 4..=13 {
                map.set(GridPos::new(3, y), Tile::Wall);
                map.set(GridPos::new(11, y), Tile::Wall);
            }
            for y in 5..=12 {
                for x in 4..=10 {
                    map.set(GridPos::new(x, y), Tile::JadeFloor);
                }
            }
            map.set(GridPos::new(7, 13), Tile::WoodFloor);
            map.set(GridPos::new(7, 4), Tile::Window);
            reset_academy_room(sim, player, "Academy Ch.11: Nine-Grade Crucible & Seclusion Grotto", map, GridPos::new(14, 12));
            {
                let mut sm = sim.world_mut().resource_mut::<SurfaceMap>();
                sm.0.insert(GridPos::new(6, 8), SurfaceCell { kind: SurfaceKind::SpiritVein, ttl: None });
                sm.0.insert(GridPos::new(7, 8), SurfaceCell { kind: SurfaceKind::SpiritVein, ttl: None });
            }
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "wooden_door", Some("wood"), GridPos::new(7, 13), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "jade_meditation_bed", Some("spirit_jade"), GridPos::new(5, 6), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "dao_bookshelf", Some("ironwood"), GridPos::new(9, 6), None, false, None);
            spawn_tutorial_mentor(sim, "sect_elder", "Patriarch Jindan", "sect_elder", GridPos::new(14, 9), "azure_cloud_sect");
            // Seed Foundation Establishment peak ready for Biguan & Golden Core breakthrough.
            let (last_stage, prog_req) = sim
                .content()
                .realms
                .get("foundation_establishment")
                .map_or((2, 180), |r| (r.last_stage(), r.progress_per_stage));
            if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
                c.realm = "foundation_establishment".to_string();
                c.stage = last_stage;
                c.progress = prog_req;
                c.heart_demon = 0;
                c.breakthrough_aid = 50;
                c.method = Some("azure_cloud_sutra".to_string());
            }
            *sim.world_mut().resource_mut::<crate::manuals::ManualFragmentState>() =
                crate::manuals::ManualFragmentState::default();
            crate::cultivation::recompute_stats(sim.world_mut(), player);
            if let Some(mut h) = sim.world_mut().get_mut::<Health>(player) {
                h.current = h.max;
            }
            if let Some(mut q) = sim.world_mut().get_mut::<Qi>(player) {
                q.current = q.max;
            }
            spawn_tutorial_floor_item(sim, "fragment_nine_yin_upper", GridPos::new(13, 10), None, None);
            spawn_tutorial_floor_item(sim, "fragment_nine_yin_middle", GridPos::new(15, 10), None, None);
            spawn_tutorial_floor_item(sim, "fragment_nine_yin_lower", GridPos::new(14, 11), None, None);
            spawn_tutorial_supply_chest(
                sim,
                GridPos::new(16, 10),
                "Crucible Preparation Chest",
                &[
                    ("tribulation_ward_jade", None, None),
                    ("soul_cleansing_incense", None, None),
                    ("meridian_mending_pill", None, None),
                    ("qi_gathering_pill", None, None),
                    ("spirit_stone", None, None),
                ],
            );
        }
        19 => {
            let mut map = TileMap::new(28, 18, Tile::Wall);
            for y in 2..16 {
                for x in 2..26 {
                    map.set(GridPos::new(x, y), Tile::Floor);
                }
            }
            // West Shadow Alley pavement + North-East Captive Cell floor
            for y in 4..=12 {
                for x in 4..=10 {
                    map.set(GridPos::new(x, y), Tile::PavedRoad);
                }
            }
            for y in 4..=9 {
                for x in 18..=24 {
                    map.set(GridPos::new(x, y), Tile::WoodFloor);
                }
            }
            reset_academy_room(
                sim,
                player,
                "Academy Ch.19: Shadow Alley, Brig Yard & Companion Hearth",
                map,
                GridPos::new(14, 12),
            );
            let p_sid = sim.world().get::<StableId>(player).map_or(0, |s| s.0);
            spawn_tutorial_mentor(sim, "masked_cutthroat", "Rogue-Captain Han", "masked_cutthroat", GridPos::new(14, 9), "willow_ford");
            let _ = crate::furniture::spawn_furniture(
                sim.world_mut(),
                "town_alarm_gong",
                Some("bronze"),
                GridPos::new(8, 6),
                None,
                false,
                None,
            );
            if let Some(mark) = spawn_tutorial_mentor(sim, "merchant", "Gilded Merchant Wu", "merchant", GridPos::new(7, 9), "market_town") {
                if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(mark) {
                    w.copper = w.copper.max(180);
                }
                if let Some(trinket) = crate::items::spawn_standard_item(sim.world_mut(), "qi_gathering_pill")
                    && let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(mark)
                {
                    inv.items.push(trinket);
                }
            }
            if let Some(cap) = spawn_tutorial_mentor(sim, "jackal_bandit", "Bound Bandit Captive", "jackal_bandit", GridPos::new(20, 7), "black_wind_bandits") {
                sim.world_mut().entity_mut(cap).insert(CagedCaptive {
                    captor_id: p_sid,
                    orig_faction: "black_wind_bandits".to_string(),
                    interrogations: 0,
                });
            }
            if let Some(comp) = spawn_tutorial_mentor(sim, "sect_disciple", "Swordsman Su", "sect_disciple", GridPos::new(13, 12), "azure_cloud_sect") {
                sim.world_mut().entity_mut(comp).insert((
                    Companion { leader: p_sid },
                    crate::companions::CompanionOrder {
                        doctrine: crate::companions::CompanionDoctrine::HoldEvadeTribulation,
                        ..Default::default()
                    },
                ));
            }
            if let Some(mut ls) = sim.world_mut().get_mut::<crate::skills::LearnedSkills>(player) {
                ls.core.insert(
                    crate::skills::SkillId::Pickpocketing,
                    crate::skills::SkillProgress { level: 12, xp: 0, hinted: true },
                );
                ls.core.insert(
                    crate::skills::SkillId::BreathStealth,
                    crate::skills::SkillProgress { level: 12, xp: 0, hinted: true },
                );
            }
            if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
                w.copper = w.copper.max(120);
            }
            for _ in 0..3 {
                if let Some(p_item) = crate::items::spawn_standard_item(sim.world_mut(), "minor_healing_pill")
                    && let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(player)
                {
                    inv.items.push(p_item);
                }
            }
            spawn_tutorial_supply_chest(
                sim,
                GridPos::new(16, 10),
                "Rogue & Party Supply Chest",
                &[
                    ("silk_face_veil", None, None),
                    ("minor_healing_pill", None, None),
                    ("minor_healing_pill", None, None),
                    ("qi_gathering_pill", None, None),
                    ("cloth_bolt", None, None),
                ],
            );
        }
        20 => {
            let mut map = TileMap::new(28, 18, Tile::Wall);
            for y in 2..16 {
                for x in 2..26 {
                    map.set(GridPos::new(x, y), Tile::Floor);
                }
            }
            for y in 4..=10 {
                for x in 4..=12 {
                    map.set(GridPos::new(x, y), Tile::JadeFloor);
                }
            }
            for y in 4..=12 {
                for x in 18..=24 {
                    map.set(GridPos::new(x, y), Tile::PavedRoad);
                }
            }
            reset_academy_room(
                sim,
                player,
                "Academy Ch.20: Forbidden Altar, Ancestral Hall & Duel Courtyard",
                map,
                GridPos::new(14, 12),
            );
            spawn_tutorial_mentor(sim, "sect_elder", "Elder Mo of the Forbidden Pavilion", "sect_elder", GridPos::new(14, 9), "azure_cloud_sect");
            let _ = crate::furniture::spawn_furniture(
                sim.world_mut(),
                "ancestral_altar",
                Some("spirit_jade"),
                GridPos::new(7, 6),
                None,
                false,
                None,
            );
            let _ = crate::furniture::spawn_furniture(
                sim.world_mut(),
                "alchemy_tripod",
                Some("iron"),
                GridPos::new(22, 11),
                None,
                false,
                None,
            );
            if let Some(disc) = spawn_tutorial_mentor(sim, "sect_disciple", "Disciple Lin", "sect_disciple", GridPos::new(11, 8), "azure_cloud_sect") {
                crate::social::remember(sim.world_mut(), disc, player, "loyal oath-brother in the academy", 45, false);
            }
            if let Ok(corpse) = sim.spawn_creature("sect_elder", GridPos::new(18, 9), false) {
                sim.world_mut().entity_mut(corpse).remove::<HostileAi>();
                sim.world_mut().entity_mut(corpse).remove::<BlocksMovement>();
                sim.world_mut().entity_mut(corpse).insert((
                    DisplayName("Fallen Golden-Core Elder".to_string()),
                    ProperName,
                    Dead,
                    Corpse { decay_ticks: 9000, harvested: 0 },
                    SpiritRoot("azure_thunder_root".to_string()),
                    Cultivation {
                        realm: "golden_core".to_string(),
                        stage: 1,
                        method: Some("azure_cloud_sutra".to_string()),
                        ..Default::default()
                    },
                ));
            }
            if let Some(mut c) = sim.world_mut().get_mut::<Cultivation>(player) {
                c.realm = "foundation_establishment".to_string();
                c.stage = 1;
            }
            if let Some(mut w) = sim.world_mut().get_mut::<Wallet>(player) {
                w.copper = w.copper.max(250);
            }
            {
                let cur_day = (sim.world().resource::<GameTime>().ticks / crate::systems::TICKS_PER_DAY + 1) as u32;
                let mut lb = sim.world_mut().resource_mut::<crate::living_bonds::LivingBondsState>();
                lb.duel_pacts.push(crate::living_bonds::ThreeYearDuelPact {
                    rival_name: "Young Master Shen".to_string(),
                    faction_id: "azure_cloud_sect".to_string(),
                    faction_name: "Azure Cloud Sect".to_string(),
                    due_day: cur_day + 30,
                    resolved: false,
                    won: false,
                });
            }
            spawn_tutorial_floor_item(sim, "ancestral_spirit_tablet", GridPos::new(13, 10), None, None);
            spawn_tutorial_supply_chest(
                sim,
                GridPos::new(16, 10),
                "Forbidden Pavilion Chest",
                &[
                    ("soul_cleansing_incense", None, None),
                    ("corpse_refining_talisman", None, None),
                    ("minor_healing_pill", None, None),
                    ("qi_gathering_pill", None, None),
                ],
            );
        }
        _ => {}
    }

    sim.refresh_vision();
    let shield_note = if safe_practice { "Safe Practice: ON" } else { "Safe Practice: OFF" };
    push_log(
        sim.world_mut(),
        format!("Entered {} ({shield_note}, follow the top Tutorial objective).", chapter_info(ch).title),
    );
}

impl Simulation {
    pub fn tutorial_state(&self) -> &TutorialState {
        self.world().resource::<TutorialState>()
    }

    pub fn tutorial_hint(&self) -> Option<String> {
        self.tutorial_state().hud_banner()
    }

    pub fn tutorial_ui_snapshot(&mut self) -> TutorialUiSnapshot {
        build_tutorial_ui_snapshot_for(self, false)
    }

    pub fn tutorial_ui_snapshot_for(&mut self, mobile: bool) -> TutorialUiSnapshot {
        build_tutorial_ui_snapshot_for(self, mobile)
    }

    pub fn set_tutorial_safe_practice(&mut self, enabled: bool) {
        self.set_tutorial_safe_practice_inner(enabled, true);
    }

    pub(crate) fn set_tutorial_safe_practice_inner(&mut self, enabled: bool, record: bool) {
        self.world_mut().resource_mut::<TutorialState>().safe_practice = enabled;
        if record {
            self.push_replay(ReplayCommand::SetTutorialSafePractice(enabled));
        }
        let state_lbl = if enabled { "ON (lethal mishaps cushioned)" } else { "OFF (full hardcore lethality)" };
        push_log(self.world_mut(), format!("Tutorial Safe Practice set to {state_lbl}."));
    }

    pub fn continue_tutorial_in_sandbox(&mut self) {
        self.continue_tutorial_in_sandbox_inner(true);
    }

    pub(crate) fn continue_tutorial_in_sandbox_inner(&mut self, record: bool) {
        {
            let mut tut = self.world_mut().resource_mut::<TutorialState>();
            tut.active = false;
            tut.safe_practice = false;
            tut.academy_mode = false;
        }
        if record {
            self.push_replay(ReplayCommand::ContinueTutorialToSandbox);
        }
        push_log(
            self.world_mut(),
            "Graduated from Tutorial Academy into the open Jianghu sandbox! Safe Practice shield removed, walk your Dao freely.",
        );
    }

    pub fn tutorial_ui_milestone(&mut self, tag: &str) -> bool {
        self.tutorial_ui_milestone_inner(tag, true)
    }

    /// Skip the current active tutorial step (prevents players ever feeling stuck).
    pub fn skip_tutorial_step(&mut self) -> bool {
        let Some(idx) = self.tutorial_state().active_step_index() else {
            return false;
        };
        mark_step(self.world_mut(), 1u8 << idx);
        true
    }

    /// Reset and replay the active tutorial chapter cleanly.
    pub fn replay_tutorial_chapter(&mut self) {
        let (ch, safe) = {
            let t = self.tutorial_state();
            (t.chapter, t.safe_practice)
        };
        setup_tutorial_chapter(self, ch, safe);
    }

    /// Dismiss a Just-in-Time Smart Dao Tip permanently for this run.
    pub fn dismiss_jit_tip(&mut self, tip_id: &str) {
        let mut tut = self.world_mut().resource_mut::<TutorialState>();
        if !tip_id.is_empty() {
            tut.shown_jit_tips.insert(tip_id.to_string());
        }
        if tut.active_jit_tip_id.as_deref() == Some(tip_id) || tip_id.is_empty() {
            tut.active_jit_tip_id = None;
        }
    }

    /// Seed already-dismissed JIT tip IDs persisted in client settings.
    pub fn sync_dismissed_jit_tips(&mut self, ids: &[String]) {
        let mut tut = self.world_mut().resource_mut::<TutorialState>();
        for id in ids {
            if !id.is_empty() {
                tut.shown_jit_tips.insert(id.clone());
            }
        }
        if let Some(cur) = tut.active_jit_tip_id.as_deref()
            && tut.shown_jit_tips.contains(cur)
        {
            tut.active_jit_tip_id = None;
        }
    }

    /// Evaluate and return at most one active Just-in-Time Smart Dao Tip during normal play.
    pub fn evaluate_jit_tip(&mut self) -> Option<JitDaoTipView> {
        evaluate_jit_tip(self.world_mut())
    }

    pub(crate) fn tutorial_ui_milestone_inner(&mut self, tag: &str, record: bool) -> bool {
        let flag = match tag {
            "feng_shui_overlay" => MS_FENG_SHUI_OVERLAY,
            "world_atlas" => MS_OPENED_WORLD_ATLAS,
            "social_panel" => MS_SOCIAL_OR_QUEST_PANEL,
            "inspect_npc" => MS_PROBED_OR_INSPECTED_NPC,
            "sect_panel" => MS_SECT_PANEL,
            "clan_panel" | "imperial_gate" | "world_panel" => MS_CLAN_OR_GATE,
            "dianxue_panel" => MS_DIANXUE_OR_MEDICINE,
            "tianji_panel" => MS_TIANJI_MASK_OR_RUMOR,
            "auction_panel" => MS_AUCTION_BID,
            "split_storage" => MS_AUTO_BAG_OR_LOCK,
            "crime_panel" => MS_CRIME_OR_STEALTH,
            "captives_panel" => MS_CAPTIVE_ACTION,
            "companion_panel" => MS_COMPANION_ACTION,
            "architect_dongfu" => MS_ARCHITECT_OR_KIT,
            "oaths_panel" => MS_OATH_DISCIPLE_OR_TABLET,
            "organ_panel" => MS_FORBIDDEN_ORGAN,
            "duel_desk" => MS_DUEL_OR_PILL_LURE,
            _ => 0,
        };
        if flag == 0 {
            return false;
        }
        let (before_flags, before_mask) = {
            let t = self.world().resource::<TutorialState>();
            (t.milestone_flags, t.completed_mask)
        };
        mark_milestone(self.world_mut(), flag);
        let (after_flags, after_mask) = {
            let t = self.world().resource::<TutorialState>();
            (t.milestone_flags, t.completed_mask)
        };
        if record && (before_flags & flag) == 0 {
            self.push_replay(ReplayCommand::TutorialUiMilestone(tag.to_string()));
        }
        before_flags != after_flags || before_mask != after_mask
    }

    /// Helper hook used by emergent alchemy / cauldron & Natal Fabao calls in replayable mode.
    pub(crate) fn on_cauldron_action_for_tutorial(&mut self, act: &NatalAlchemyAction) {
        match act {
            NatalAlchemyAction::BrewEmergentCauldron(_) => {
                mark_milestone(self.world_mut(), MS_CAULDRON_BREWED);
            }
            NatalAlchemyAction::ForgeOrNurtureNatalFabao | NatalAlchemyAction::ProjectArtifactSpiritAvatar => {
                mark_milestone(self.world_mut(), MS_NATAL_FABAO);
            }
            _ => {}
        }
    }
}
