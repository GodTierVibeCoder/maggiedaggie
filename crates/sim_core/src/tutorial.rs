//! V2.8 + V5.10 6-Chapter Tutorial Academy, Side-by-Side Live Example Chambers,
//! Safe Practice Protection, Visual Tile/HUD Pulse Targets, and Searchable Dao Compendium.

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

pub const MS_BREAKTHROUGH_ATTEMPTED: u32 = 1 << 0;
pub const MS_HARVESTED_NODE: u32 = 1 << 1;
pub const MS_CAULDRON_BREWED: u32 = 1 << 2;
pub const MS_FENG_SHUI_OVERLAY: u32 = 1 << 3;
pub const MS_ARCHITECT_OR_KIT: u32 = 1 << 4;
pub const MS_PROBED_OR_INSPECTED_NPC: u32 = 1 << 5;
pub const MS_SOCIAL_OR_QUEST_PANEL: u32 = 1 << 6;
pub const MS_OPENED_WORLD_ATLAS: u32 = 1 << 7;
pub const MS_SOUL_ART_USED: u32 = 1 << 8;
pub const MS_TALKED_NPC: u32 = 1 << 9;

fn default_chapter() -> u8 {
    1
}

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
    pub milestone_flags: u32,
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
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TutorialChapterInfo {
    pub chapter: u8,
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
    "Step onto '>' stairs and press '>' (Shift+.) to enter Floor 2 Cavern.",
    "Attack a cave beast or press '1' to cast your Technique.",
    "Press 'g' ('★ Pick Up All' for piles) and open Keep-Open Inventory ('i') to equip/pin Q1..Q4.",
    "Climb back up '<' to the surface and press Tab to enter the Overworld.",
];

const CH1_STEPS_MOBILE: [&str; 6] = [
    "Use the D-Pad to walk beside Mentor Elder and tap 'Talk' (or tap them).",
    "Tap '☰ Menus -> Med' (or 'Cult') to Meditate and gather Qi.",
    "Step onto '>' stairs with the D-Pad and tap 'Descend' to enter Floor 2 Cavern.",
    "Bump a cave beast with the D-Pad or tap hotbar slot [1] to cast your Technique.",
    "Step over loot, tap 'Get' ('★ Pick Up All' on piles), then tap 'Inv' to equip or pin Q1..Q4.",
    "Stand on '<' and tap 'Ascend', then tap '☰ Menus -> Map' to enter the Overworld.",
];

const CH2_STEPS: [&str; 4] = [
    "Right-click Mentor Elder Qingxuan and choose Talk.",
    "Open Keep-Open Inventory ('i') or Cult ('v') -> Scriptures & Arts to mend meridians or study Azure Cloud Sutra.",
    "Stand on the Left Chamber's Spirit Vein [7,8] and run Chunked Meditation ('m' or Cult 'v' -> 1 Day / Until Bottleneck).",
    "Open Three-Paths Cultivation ('v'), inspect the 14-Meridian Pixel Scroll, and click ★ Attempt Realm Breakthrough.",
];

const CH2_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Mentor Elder Qingxuan with the D-Pad and tap 'Talk'.",
    "Tap 'Inv' (or 'Cult' -> Scriptures & Arts) to mend meridians or study Azure Cloud Sutra.",
    "Stand on the Left Chamber's Spirit Vein [7,8] and tap 'Cult' -> '1 Day' / 'Until Bottleneck'.",
    "Inside 'Cult', inspect the 14-Meridian Pixel Scroll and tap ★ Attempt Realm Breakthrough.",
];

const CH3_STEPS: [&str; 5] = [
    "Right-click Mentor Master Lu and choose Talk.",
    "Harvest Ironwood Timber Logs from tree [5,6] (Right-click -> Harvest, trains Logging up to Lv.999).",
    "Stand beside Sawhorse [9,6] and open Split-Pane Crafting Studio ('r') to refine Timber Planks (Stage 1).",
    "Stand beside Joiner Workbench [9,8] and use Crafting Studio ('r') to pick materials & craft a Furniture Kit (Stage 2).",
    "Approach Steady Pill Cauldron [21,7] and brew a pill in Crafting Studio ('r' or 'Shift+N').",
];

const CH3_STEPS_MOBILE: [&str; 5] = [
    "Walk beside Mentor Master Lu with the D-Pad and tap 'Talk'.",
    "Stand beside Ironwood tree [5,6] and tap 'Use' (or tap the tree) to Harvest & train Logging (cap 999).",
    "Stand beside Sawhorse [9,6] and tap 'Craft' (watch green Workstation pills!) to refine Planks (Stage 1).",
    "Stand beside Joiner Workbench [9,8] and tap 'Craft' to pick materials & batch-craft a Furniture Kit (Stage 2).",
    "Approach Steady Pill Cauldron [21,7] and tap 'Craft' (or '☰ Menus -> Fabao') to brew a pill.",
];

const CH4_STEPS: [&str; 4] = [
    "Right-click Mentor Geomancer Lin and choose Talk.",
    "Toggle the Live Feng Shui Overlay ('Shift+F') to compare Left Supreme vs Right Baleful.",
    "Enter the Right Chamber & dismantle the clashing Smelting Furnace [22,7] (Right-click -> Furniture).",
    "Build a floor/window via 'F9' (Arch) OR open Keep-Open Inventory ('i') and Assemble your Tea Table Kit.",
];

const CH4_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Mentor Geomancer Lin with the D-Pad and tap 'Talk'.",
    "Tap '☰ Menus -> FengShui' to compare Left Supreme vs Right Baleful Feng Shui.",
    "Enter the Right Chamber, stand next to Furnace [22,7], tap 'Use' (or long-press) -> Reclaim / Smash.",
    "Tap '☰ Menus -> Arch' to lay a floor/window OR tap 'Inv' to Assemble your Tea Table Kit.",
];

const CH5_STEPS: [&str; 4] = [
    "Probe or inspect Veiled Sword-Wanderer [17,9] (Right-click -> Status, then 'p').",
    "Converse with Mentor Envoy Su, open Quests ('j'), or attempt a Gate Entrance Trial at Sect Hall ('F6').",
    "Step out onto the Continental Overworld map by pressing Tab.",
    "Open the Zoomable World Atlas ('Shift+M' or Atlas) to inspect provinces.",
];

const CH5_STEPS_MOBILE: [&str; 4] = [
    "Walk near Veiled Sword-Wanderer [17,9], tap them -> Status, then tap 'Probe Aura'.",
    "Tap 'Talk' beside Mentor Envoy Su, tap 'Quests', or visit '☰ Menus -> Sect' for Gate Entrance Trials.",
    "Tap '☰ Menus -> Map' to step out onto the Continental Overworld map.",
    "Tap the top-right Mini-Map (or '☰ Menus -> Atlas') to inspect provinces.",
];

const CH6_STEPS: [&str; 4] = [
    "Right-click Mentor Sovereign Wuhen and choose Talk.",
    "Open Three-Paths Cultivation ('v' / 'Shift+B') -> 'Body (Ti Xiu)' tab, train Body Stance ('1 Day'), Feast Beast Meat, or lock 500kg Shackles.",
    "Inside 'Body (Ti Xiu)', run Boiling Blood Bath (or cultivate past 30 Crucible / ★ Body Realm Breakthrough).",
    "Switch to 'Soul & Mind-Sea' inside 'Cult' ('v'), contemplate ('1 Turn' / '1 Day'), or Refine Soul Sense.",
];

const CH6_STEPS_MOBILE: [&str; 4] = [
    "Walk beside Mentor Sovereign Wuhen with the D-Pad and tap 'Talk'.",
    "Tap 'Cult' -> 'Body (Ti Xiu)' tab, train Body Stance ('1 Day'), Feast Beast Meat, or lock 500kg Shackles.",
    "Inside 'Body (Ti Xiu)', tap 'Boiling Blood Bath' or cultivate past 30 Crucible / Body Breakthrough.",
    "Switch to 'Soul & Mind-Sea' inside 'Cult', tap '1 Turn' / '1 Day', or tap 'Refine Soul Sense'.",
];

const CHAPTERS: [TutorialChapterInfo; 6] = [
    TutorialChapterInfo {
        chapter: 1,
        title: "Ch. 1 — Mortal Survival & Tactical Combat",
        difficulty: "Beginner · Sandbox Bridge",
        summary: "Learn movement, Mentor dialogue, meditation, cavern diving, aimed/technique combat, looting, and stepping onto the living Jianghu Overworld. Graduates can keep playing cleanly in the live sandbox!",
        live_example: "Playable Willow Ford village & Floor-2 Cavern with Safe Practice shield enabled by default.",
        can_continue_sandbox: true,
        steps: &CH1_STEPS,
    },
    TutorialChapterInfo {
        chapter: 2,
        title: "Ch. 2 — Qi Cultivation, Meridians & Breakthroughs",
        difficulty: "Core Systems",
        summary: "Use the Three-Paths Cultivation Studio ('v') with its 14-Meridian Pixel Scroll, Chunked Meditation (1t / 1d / 7d / Until Bottleneck), and the Split-Seal Breakthrough Ceremony while seeing how Spirit Veins accelerate Qi.",
        live_example: "Side-by-side Chambers: Left Spirit-Vein Jade Sanctuary (+Qi/Progress surge) vs. Right Barren Stone Room.",
        can_continue_sandbox: false,
        steps: &CH2_STEPS,
    },
    TutorialChapterInfo {
        chapter: 3,
        title: "Ch. 3 — Foraging, Tools, Split-Pane Crafting & Alchemy",
        difficulty: "Economy & Craft",
        summary: "Train Gathering skills (cap Lv.999) and use the Split-Pane Crafting Studio ('r') with live green Workstation badges, wrapped recipes, Five-Element material choices, batch crafting, and Steady Flame alchemy.",
        live_example: "Side-by-side Workshop & Dual Cauldrons: Steady Tripod vs. Ash-scorched Overdrive Explosion Demo.",
        can_continue_sandbox: false,
        steps: &CH3_STEPS,
    },
    TutorialChapterInfo {
        chapter: 4,
        title: "Ch. 4 — Dongfu Building, Architect Mode & Living Feng Shui",
        difficulty: "Estate & Geomancy",
        summary: "Read live Five-Element room Feng Shui with Shift+F, identify why Water bathtubs clash next to Fire furnaces, repair a Baleful room hands-on, and build with Architect tools.",
        live_example: "Side-by-side Chambers: Left Supreme Grotto-Heaven (Jade + Bookshelf) vs. Right Baleful Clash (Furnace + Bath Tub).",
        can_continue_sandbox: false,
        steps: &CH4_STEPS,
    },
    TutorialChapterInfo {
        chapter: 5,
        title: "Ch. 5 — Living Jianghu, Sects, Aura Probe & World Atlas",
        difficulty: "Politics & Exploration",
        summary: "Pierce NPC Aura Fog with Divine Sense Probing (p), check commissions & standing (j), traverse the Continental Overworld (Tab), and inspect trade/terrain overlays on the Atlas (Shift+M).",
        live_example: "Envoy Pavilion with an obscured Wanderer (hidden motives revealed on Probe) + full Continental Atlas access.",
        can_continue_sandbox: false,
        steps: &CH5_STEPS,
    },
    TutorialChapterInfo {
        chapter: 6,
        title: "Ch. 6 — Three-Paths Studio: Ti Xiu, Pure Soul & Xinmo",
        difficulty: "Advanced / Wacky",
        summary: "Master Body Tempering (Ti Xiu) & Pure Soul / Mind-Sea inside the unified Three-Paths Cultivation Studio ('v' / 'Shift+B') — complete with dedicated pixel-art scrolls, chunked training, 500 kg Shackles, Telekinetic Blades, and Xinmo arts.",
        live_example: "Three-Path Sovereign Hall with Ti Xiu crucible hearth, Soul sword rack, and Xinmo ancestral altar.",
        can_continue_sandbox: false,
        steps: &CH6_STEPS,
    },
];

pub fn tutorial_chapters() -> &'static [TutorialChapterInfo] {
    &CHAPTERS
}

pub fn chapter_info(chapter: u8) -> &'static TutorialChapterInfo {
    let idx = (chapter.clamp(1, 6) - 1) as usize;
    &CHAPTERS[idx]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TutorialChapterView {
    pub chapter: u8,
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
    match chapter.clamp(1, 6) {
        1 => &CH1_STEPS_MOBILE,
        2 => &CH2_STEPS_MOBILE,
        3 => &CH3_STEPS_MOBILE,
        4 => &CH4_STEPS_MOBILE,
        5 => &CH5_STEPS_MOBILE,
        _ => &CH6_STEPS_MOBILE,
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

const COMPENDIUM_ENTRIES: [CompendiumEntry; 24] = [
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
        worked_example: "Equip Lightning-Ward Jades before tribulation—or kite hostile enemies beneath incoming lightning arcs for Trespasser Wrath!",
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
        worked_example: "Rising reputation tiers unlock 10–25% merchant discounts and Honorary Elder Council seats.",
        keywords: "quest reputation sect colony nemesis faction hierarchy",
    },
    CompendiumEntry {
        category: 5,
        title: "Continental Overworld & Zoomable World Atlas",
        hotkeys: "Tab · Shift+M · Walk Map Border",
        summary: "Walk off any local border tile or press Tab to hike across provinces, hail Spirit-Skiffs across rivers, warp via Ancient Teleport Arrays, and inspect overlays on Shift+M.",
        worked_example: "Switch World Atlas tabs between Terrain, Faction Territory, Spirit-Vein Heatmap, and Discovered Landmarks.",
        keywords: "overworld atlas map province skiff teleport array travel",
    },
    CompendiumEntry {
        category: 6,
        title: "Rootless Body-Tempering Ascension (Ti Xiu)",
        hotkeys: "Cult ('v' -> Body tab) · Shift+B",
        summary: "Cultivators with 0 Spirit Root—or shattered Dantians—forge 9 Ti Xiu Body Realms via the Three-Paths Cultivation Studio's Body (Ti Xiu) scroll: Chunked Body Stance training, Beast-Meat Feasts, Yao-Blood Baths, and 500 kg Shackles.",
        worked_example: "Wear 500 kg Shackles in combat or stance drills for bonus Crucible progress, then unlatch them for a 12-turn kinetic burst.",
        keywords: "ti xiu body tempering shackles yao blood meat feast crucible",
    },
    CompendiumEntry {
        category: 6,
        title: "Pure Soul Sovereign & Telekinetic Blade Arrays",
        hotkeys: "Cult ('v' -> Soul tab) · Shift+B",
        summary: "Develop Soul-Force independently inside the Three-Paths Cultivation Studio's Soul & Mind-Sea scroll: Chunked Soul Contemplation, Mind-Maze Illusion Domains, Astral Yin-Soul projection, and orbiting Telekinetic Spirit-Blades.",
        worked_example: "Ch. 6 Stage 4: Open 'Cult' -> Soul & Mind-Sea tab and cultivate or invoke Refine Soul Sense & Telekinetic Blades.",
        keywords: "pure soul telekinetic sword array astral projection illusion domain",
    },
    CompendiumEntry {
        category: 6,
        title: "Playable Non-Human Species & Heart Demon (Xinmo)",
        hotkeys: "Shift+B · Character Creation",
        summary: "Live as a Spirit Beast (Huaxing disguise), Sword Spirit (devour metals, bond Wielder), Yin Ghost (phase 1-tile walls), Plant Spirit (root growth), Bronze Automaton (4–6 arms), or Mind-Sea Xinmo.",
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
        summary: "Check heirs, ancestral Spirit Tablets, and family heirlooms with 't'. Inspect 150–1,000 year simulated continental wars, fallen sect ruins, and relic lineages in Legends ('F7').",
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
        hotkeys: "Shift+I · ] · Shift+U",
        summary: "Climb Mortal Empire Civil/Military ranks (Shift+I) or ascend into the 33-Heaven Celestial Court (]) where officials rig tribulations, dodge Censor audits, and raid Immortal Peach Vaults (Shift+U).",
        worked_example: "Time flows 12x–60x faster down in the Mortal Realm whenever you linger inside the Immortal Planes.",
        keywords: "empire throne longqi heavenly court censorate diyu celestial",
    },
    CompendiumEntry {
        category: 0,
        title: "Settings, Save Backup & Safe Practice Shield",
        hotkeys: "Cfg · F2 / F3 · Export/Import JSON",
        summary: "Press F2 to quicksave cleanly across desktop, browser IndexedDB, and mobile sandboxes. Export or Import full Save JSON backups anytime in Settings, or toggle Safe Practice during tutorials.",
        worked_example: "If 'j' isn't opening Quests, ensure optional Vi-keys movement (hjkl) is unchecked in Settings.",
        keywords: "save backup json settings safe practice vi keys quests j",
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
            if (self.completed_mask & BIT_TALK_ELDER) == 0 {
                return Some(if mobile {
                    "Walk beside Village Elder and tap 'Talk' (or tap them)"
                } else {
                    "Right-click Village Elder -> Talk / Trade (t)"
                });
            } else if (self.completed_mask & BIT_MEDITATE) == 0 {
                return Some(if mobile {
                    "Tap '☰ Menus -> Med' to Meditate & gather Qi"
                } else {
                    "Press 'm' to Meditate & gather Qi"
                });
            } else if (self.completed_mask & BIT_ENTER_CAVERN) == 0 {
                return Some(if mobile {
                    "Stand on '>' stairs & tap 'Descend' for Floor 2 Cavern"
                } else {
                    "Stand on '>' stairs & press '>' to enter Floor 2 Cavern"
                });
            } else if (self.completed_mask & BIT_COMBAT_TECH) == 0 {
                return Some(if mobile {
                    "Bump a cave beast or tap slot [1] to cast your Technique"
                } else {
                    "Fight a cave beast or press '1' to cast your Technique"
                });
            } else if (self.completed_mask & BIT_LOOT_PILL) == 0 {
                return Some(if mobile {
                    "Step on loot & tap 'Get', then tap 'Inv' to use/equip an item"
                } else {
                    "Press 'g' to pick up loot & 'i' to use/equip an item"
                });
            } else if (self.completed_mask & BIT_OVERWORLD) == 0 {
                return Some(if mobile {
                    "Stand on '<', tap 'Ascend', then '☰ Menus -> Map' for the Overworld"
                } else {
                    "Climb back to surface & press Tab to enter the 80x50 Overworld"
                });
            }
        }
        let steps = steps_for_chapter(self.chapter, mobile);
        self.active_step_index().and_then(|idx| steps.get(idx).copied())
    }

    pub fn current_example_tip(&self) -> &'static str {
        self.current_example_tip_for(false)
    }

    pub fn current_example_tip_for(&self, mobile: bool) -> &'static str {
        let info = chapter_info(self.chapter);
        match (self.chapter, self.active_step_index()) {
            (1, Some(0)) => "Mentor Elder Song adjusts hints live as you finish steps.",
            (1, Some(2)) => {
                if mobile {
                    "Caverns hold ore, herbs, and beasts — tap 'Ascend' on '<' anytime if wounded."
                } else {
                    "Caverns hold ore, herbs, and beasts—climb '<' anytime if wounded."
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
            (6, Some(_)) => "Ti Xiu uses 0 Spirit Root; Pure Soul uses Soul-Force; Mind-Sea Xinmo steals NPC vessels.",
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

pub fn mark_milestone(world: &mut World, flag: u32) {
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
            format!("[Safe Practice] {cause} would normally maim/kill an unprepared cultivator—HP stabilized!"),
        );
    }
}

/// Mark a non-blocking Chapter-1-only tutorial bit (so loot/combat actions in Ch. 2–6 never corrupt their steps).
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

/// Mark a non-blocking tutorial milestone bit and award graduation keepsakes once all chapter steps finish.
pub fn mark_step(world: &mut World, bit: u8) {
    let finished_ch = {
        let Some(mut tut) = world.get_resource_mut::<TutorialState>() else { return };
        let valid_mask = all_mask_for_chapter(tut.chapter);
        if !tut.active || tut.completed || (bit & valid_mask) == 0 || (tut.completed_mask & bit) != 0 {
            return;
        }
        tut.completed_mask |= bit;
        if (tut.completed_mask & valid_mask) == valid_mask {
            tut.completed = true;
            Some(tut.chapter)
        } else {
            None
        }
    };

    if let Some(ch) = finished_ch {
        if let Some(player) = world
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
        if ch == 1 {
            push_log(
                world,
                "Willow Ford Tutorial complete! (+1 Spirit Stone, +1 Qi-Gathering Pill, +15 Soul exp — your Dao road lies wide open!)",
            );
        } else {
            push_log(
                world,
                format!("{ch_name} complete! (+1 Spirit Stone, +1 Qi-Gathering Pill, +15 Soul exp)"),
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

fn resolve_pulse_target(world: &mut World, ch: u8, step: Option<usize>) -> (Option<(i32, i32)>, String, String) {
    let ppos = world
        .query_filtered::<&GridPos, With<DirectPlayerControl>>()
        .iter(world)
        .next()
        .copied()
        .unwrap_or(GridPos::new(1, 1));
    let floor = world.resource::<Dungeon>().floor;
    match (ch, step) {
        (1, Some(0)) => {
            if let Some((pos, name)) = find_nearest_npc_matching(world, ppos, false, Some("elder")) {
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
        (6, Some(0)) => (Some((15, 9)), "Mentor Wuhen".to_string(), String::new()),
        (6, Some(1)) => (None, String::new(), "cultivation".to_string()),
        (6, Some(2)) => (Some((6, 8)), "Blood Bath".to_string(), "cultivation".to_string()),
        (6, Some(3)) => (None, String::new(), "cultivation".to_string()),
        _ => (None, String::new(), String::new()),
    }
}

pub fn build_tutorial_ui_snapshot(sim: &mut Simulation) -> TutorialUiSnapshot {
    build_tutorial_ui_snapshot_for(sim, false)
}

pub fn build_tutorial_ui_snapshot_for(sim: &mut Simulation, mobile: bool) -> TutorialUiSnapshot {
    let (active, academy_mode, ch, completed, safe_practice, step_idx, worked_example, objective) = {
        let tut = sim.tutorial_state();
        let steps = steps_for_chapter(tut.chapter, mobile);
        let idx = tut.active_step_index();
        let obj = idx
            .and_then(|i| steps.get(i).copied())
            .unwrap_or("Chapter complete! Review any chapter in the Academy or continue cleanly.");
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
    let step_total = info.steps.len();
    let step_title = if completed {
        format!("Complete ({step_total}/{step_total})")
    } else {
        format!("Step {}/{}", (step_idx.unwrap_or(0) + 1).min(step_total), step_total)
    };
    let (target_tile, target_tile_label, target_hud_action) = if active && !completed {
        resolve_pulse_target(sim.world_mut(), ch, step_idx)
    } else {
        (None, String::new(), String::new())
    };
    TutorialUiSnapshot {
        active,
        academy_mode,
        chapter: ch,
        chapter_title: info.title.to_string(),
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
    }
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

fn give_player_item(sim: &mut Simulation, player: Entity, item_id: &str, mat_override: Option<&str>, furn_override: Option<&str>) {
    if !sim.content().items.contains_key(item_id) {
        return;
    }
    if let Ok(ie) = sim.spawn_item(item_id, GridPos::new(1, 1)) {
        if let Some(mut inst) = sim.world_mut().get_mut::<ItemInstance>(ie) {
            if let Some(m) = mat_override {
                inst.material_id = Some(m.to_string());
            }
            if let Some(fd) = furn_override {
                inst.furniture_def = Some(fd.to_string());
            }
        }
        if let Some(fd) = furn_override {
            let fname = sim.content().furniture.get(fd).map_or(fd, |f| f.name.as_str()).to_string();
            let mat_label = mat_override
                .and_then(|m| sim.content().materials.get(m))
                .map_or("Wood", |m| m.name.as_str())
                .to_string();
            if let Some(mut dn) = sim.world_mut().get_mut::<DisplayName>(ie) {
                dn.0 = format!("{mat_label} {fname} (packed)");
            }
        }
        if let Ok(mut em) = sim.world_mut().get_entity_mut(ie) {
            em.remove::<GridPos>();
        }
        if let Some(mut inv) = sim.world_mut().get_mut::<Inventory>(player) {
            inv.items.push(ie);
        }
    }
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
    if let Some(mut gp) = w.get_mut::<GridPos>(player) {
        *gp = player_pos;
    }
    if let Some(mut travel) = w.get_mut::<AutoTravel>(player) {
        travel.0 = None;
    }
    w.entity_mut(player).remove::<Meditating>();
}

/// Configure any of the 6 Academy Tutorial Chapters (`1..=6`) deterministically.
pub fn setup_tutorial_chapter(sim: &mut Simulation, chapter: u8, safe_practice: bool) {
    let ch = chapter.clamp(1, 6);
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
            give_player_item(sim, player, "meridian_mending_pill", None, None);
            give_player_item(sim, player, "qi_gathering_pill", None, None);
            give_player_item(sim, player, "azure_cloud_manual", None, None);
            give_player_item(sim, player, "tribulation_ward_jade", None, None);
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
            let _ = crate::furniture::spawn_harvest_node(sim.world_mut(), "ore_vein", "star_iron", "raw_ore_chunk", 3, GridPos::new(5, 9));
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
            for item_id in ["cloth_bolt", "cloth_bolt", "raw_spirit_silk", "blood_ginseng", "blood_ginseng", "lingzhi", "beast_core"] {
                give_player_item(sim, player, item_id, None, None);
            }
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
            for item_id in ["timber_plank", "timber_plank", "timber_plank", "cut_stone_block", "cut_stone_block"] {
                give_player_item(sim, player, item_id, Some("ironwood"), None);
            }
            give_player_item(sim, player, "furniture_kit", Some("bamboo"), Some("tea_table"));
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
            spawn_tutorial_mentor(sim, "village_elder", "Mentor Envoy Su", "village_elder", GridPos::new(13, 9), "willow_ford");
            if let Some(stranger) = spawn_tutorial_mentor(sim, "sect_disciple", "Veiled Sword-Wanderer", "sect_disciple", GridPos::new(17, 9), "jianghu")
                && let Some(mut cult) = sim.world_mut().get_mut::<Cultivation>(stranger)
            {
                cult.realm = "foundation_establishment".to_string();
            }
            give_player_item(sim, player, "aged_spirit_wine", None, None);
            give_player_item(sim, player, "spirit_stone", None, None);
        }
        _ => {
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
            reset_academy_room(sim, player, "Academy Ch.6: Three Unorthodox Ascension Paths", map, GridPos::new(15, 12));
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "cooking_hearth", Some("sandstone"), GridPos::new(6, 6), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "medicinal_bath_tub", Some("ironwood"), GridPos::new(6, 8), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "weapon_rack", Some("iron"), GridPos::new(14, 4), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "jade_meditation_bed", Some("spirit_jade"), GridPos::new(16, 4), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "ancestral_altar", Some("ironwood"), GridPos::new(24, 7), None, false, None);
            let _ = crate::furniture::spawn_furniture(sim.world_mut(), "dao_bookshelf", Some("ironwood"), GridPos::new(24, 9), None, false, None);
            spawn_tutorial_mentor(sim, "village_elder", "Mentor Sovereign Wuhen", "village_elder", GridPos::new(15, 9), "willow_ford");
            for item_id in ["meat_bun", "meat_bun", "yao_blood_tub_essence", "yao_blood_tub_essence", "soul_cleansing_incense", "beast_core", "spirit_stone"] {
                give_player_item(sim, player, item_id, None, None);
            }
        }
    }

    sim.refresh_vision();
    let shield_note = if safe_practice { "Safe Practice: ON" } else { "Safe Practice: OFF" };
    push_log(
        sim.world_mut(),
        format!("Entered {} ({shield_note} — follow the top Tutorial objective).", chapter_info(ch).title),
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
            "Graduated from Tutorial Academy into the open Jianghu sandbox! Safe Practice shield removed — walk your Dao freely.",
        );
    }

    pub fn tutorial_ui_milestone(&mut self, tag: &str) {
        self.tutorial_ui_milestone_inner(tag, true);
    }

    pub(crate) fn tutorial_ui_milestone_inner(&mut self, tag: &str, record: bool) {
        let flag = match tag {
            "feng_shui_overlay" => MS_FENG_SHUI_OVERLAY,
            "world_atlas" => MS_OPENED_WORLD_ATLAS,
            "social_panel" => MS_SOCIAL_OR_QUEST_PANEL,
            "inspect_npc" => MS_PROBED_OR_INSPECTED_NPC,
            _ => 0,
        };
        if flag == 0 {
            return;
        }
        let before = self.world().resource::<TutorialState>().milestone_flags;
        mark_milestone(self.world_mut(), flag);
        if record && (before & flag) == 0 {
            self.push_replay(ReplayCommand::TutorialUiMilestone(tag.to_string()));
        }
    }

    /// Helper hook used by emergent alchemy / cauldron calls in replayable mode.
    pub(crate) fn on_cauldron_action_for_tutorial(&mut self, act: &NatalAlchemyAction) {
        if matches!(act, NatalAlchemyAction::BrewEmergentCauldron(_)) {
            mark_milestone(self.world_mut(), MS_CAULDRON_BREWED);
        }
    }
}
