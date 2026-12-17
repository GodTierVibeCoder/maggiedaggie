//! Playable non-human species mechanics:
//! - Spirit Beast (Yao): feral claw vigor, *Huaxing* human transformation & essence digestion
//! - Sword & Treasure Spirit (Qi Ling): metal devouring, natural Sword-Flight, and hybrid NPC Wielder symbiosis
//! - Yin Ghost / Awakened Jiangshi: thin-wall/door phasing, midday sun burn vs. nocturnal Yin mastery & corpse stitching
//! - Plant Spirit / Shrine Deity: rooted photosynthesis, accelerated herb growth, fire weakness
//! - Sundered Bronze Automaton: 4-to-6 arm multi-wielding, pill-poison immunity, and spirit-stone chest furnace

use crate::components::*;
use crate::content::ContentRegistry;
use crate::dungeon::Dungeon;
use crate::events::{EventQueue, SimEvent};
use crate::grid::{Direction, GridPos};
use crate::save::ReplayCommand;
use crate::social::SocialGraph;
use crate::systems::{GameTime, TimeOfDay, TurnOutcome, capitalize, label, push_log, push_log_seen};
use crate::world_sim::{SiteKind, WorldState};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PlayableSpecies {
    #[default]
    Human,
    SpiritBeast,
    SwordSpirit,
    YinGhost,
    PlantSpirit,
    BronzeAutomaton,
    HeartDemon,
}

impl PlayableSpecies {
    pub const ALL: [Self; 7] = [
        Self::Human,
        Self::SpiritBeast,
        Self::SwordSpirit,
        Self::YinGhost,
        Self::PlantSpirit,
        Self::BronzeAutomaton,
        Self::HeartDemon,
    ];

    pub fn from_id(s: &str) -> Self {
        match s {
            "spirit_beast" => Self::SpiritBeast,
            "sword_spirit" => Self::SwordSpirit,
            "yin_ghost" => Self::YinGhost,
            "plant_spirit" => Self::PlantSpirit,
            "bronze_automaton" => Self::BronzeAutomaton,
            "heart_demon" => Self::HeartDemon,
            _ => Self::Human,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Human => "human",
            Self::SpiritBeast => "spirit_beast",
            Self::SwordSpirit => "sword_spirit",
            Self::YinGhost => "yin_ghost",
            Self::PlantSpirit => "plant_spirit",
            Self::BronzeAutomaton => "bronze_automaton",
            Self::HeartDemon => "heart_demon",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Human => "Human Cultivator",
            Self::SpiritBeast => "Spirit Beast (Yao)",
            Self::SwordSpirit => "Sword Spirit (Qi Ling)",
            Self::YinGhost => "Yin Ghost / Jiangshi",
            Self::PlantSpirit => "Plant / Shrine Spirit",
            Self::BronzeAutomaton => "Sundered Bronze Automaton",
            Self::HeartDemon => "Heart Demon (Xinmo)",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Human => "Balanced two-armed mortal cultivator accepted in every town and sect.",
            Self::SpiritBeast => "Fast clawed beast; cultivates a Yaodan and unlocks Huaxing human form at Foundation+.",
            Self::SwordSpirit => "Sentient flying blade: devours metals, flies early, and optionally bonds an NPC Wielder.",
            Self::YinGhost => "Nocturnal undead: phases through 1-tile walls & stitches corpses, but fears midday sun.",
            Self::PlantSpirit => "Roots into earth to heal & speed herb growth 2x; vulnerable to open fire.",
            Self::BronzeAutomaton => "4-to-6 armed construct immune to poison/pill toxicity, powered by spirit stones.",
            Self::HeartDemon => "Mind-Sea parasite: whispers madness into an obsessed host, wins the Soul Duel, and wears their social life.",
        }
    }

    pub fn creature_id(self) -> &'static str {
        match self {
            Self::Human => "wanderer",
            Self::SpiritBeast => "playable_spirit_beast",
            Self::SwordSpirit => "playable_sword_spirit",
            Self::YinGhost => "playable_jiangshi",
            Self::PlantSpirit => "playable_plant_spirit",
            Self::BronzeAutomaton => "playable_automaton",
            Self::HeartDemon => "playable_heart_demon",
        }
    }

    pub fn default_sprite(self) -> &'static str {
        match self {
            Self::Human => "wanderer",
            Self::SpiritBeast => "player_yao_beast",
            Self::SwordSpirit => "player_sword_spirit",
            Self::YinGhost => "player_jiangshi",
            Self::PlantSpirit => "player_plant_spirit",
            Self::BronzeAutomaton => "player_automaton",
            Self::HeartDemon => "player_heart_demon",
        }
    }
}

fn default_integrity() -> u8 {
    100
}

#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NonHumanState {
    pub species: PlayableSpecies,
    #[serde(default)]
    pub human_form: bool,
    #[serde(default)]
    pub disguise_turns: u16,
    #[serde(default)]
    pub rooted: bool,
    #[serde(default = "default_integrity")]
    pub blade_integrity: u8,
    #[serde(default)]
    pub metal_absorbed: u32,
    #[serde(default)]
    pub bonded_wielder: Option<u64>,
    #[serde(default)]
    pub riding_wielder: bool,
    #[serde(default)]
    pub stitched_hp: i32,
    #[serde(default)]
    pub furnace_fuel: u32,
    #[serde(default)]
    pub extra_arms_installed: u8,
    #[serde(default)]
    pub warned_at_site: Option<u16>,
}

impl NonHumanState {
    pub fn new(species: PlayableSpecies) -> Self {
        Self {
            species,
            human_form: false,
            disguise_turns: 0,
            rooted: false,
            blade_integrity: 100,
            metal_absorbed: 0,
            bonded_wielder: None,
            riding_wielder: false,
            stitched_hp: 0,
            furnace_fuel: if species == PlayableSpecies::BronzeAutomaton { 30 } else { 0 },
            extra_arms_installed: 0,
            warned_at_site: None,
        }
    }

    pub fn hud_badge(&self, disguise_active: bool) -> String {
        match self.species {
            PlayableSpecies::Human => String::new(),
            PlayableSpecies::SpiritBeast => {
                if self.human_form || self.disguise_turns > 0 {
                    "[YAO: HUAXING]".to_string()
                } else {
                    "[YAO: FERAL]".to_string()
                }
            }
            PlayableSpecies::SwordSpirit => {
                if self.riding_wielder {
                    format!("[QI LING {}% · WIELDER]", self.blade_integrity)
                } else {
                    format!("[QI LING {}%]", self.blade_integrity)
                }
            }
            PlayableSpecies::YinGhost => {
                if disguise_active {
                    "[JIANGSHI · VEILED]".to_string()
                } else {
                    "[JIANGSHI]".to_string()
                }
            }
            PlayableSpecies::PlantSpirit => {
                if self.rooted {
                    "[PLANT: ROOTED]".to_string()
                } else if disguise_active {
                    "[PLANT · HUAXING]".to_string()
                } else {
                    "[PLANT SPIRIT]".to_string()
                }
            }
            PlayableSpecies::BronzeAutomaton => {
                let arms = 4 + self.extra_arms_installed;
                format!("[AUTOMATON {arms}-ARM · FUEL {}]", self.furnace_fuel)
            }
            PlayableSpecies::HeartDemon => {
                if disguise_active {
                    "[XINMO · VESSEL MASK]".to_string()
                } else {
                    "[XINMO PARASITE]".to_string()
                }
            }
        }
    }
}

pub fn species_of(world: &World, e: Entity) -> PlayableSpecies {
    world.get::<NonHumanState>(e).map_or(PlayableSpecies::Human, |s| s.species)
}

/// True when a non-human is legally passing in orthodox settlements via Huaxing, Veil Cloak,
/// Stealth/Soul veil, Wielder symbiosis, Illusion Array, or a vouching human companion.
pub fn is_socially_disguised(world: &World, entity: Entity) -> bool {
    let Some(st) = world.get::<NonHumanState>(entity) else {
        return true;
    };
    if st.species == PlayableSpecies::Human
        || st.human_form
        || st.disguise_turns > 0
        || (st.species == PlayableSpecies::SwordSpirit && st.riding_wielder)
        || (st.species == PlayableSpecies::HeartDemon
            && world
                .get_resource::<crate::ascension_paths::AscensionPathsState>()
                .is_some_and(|ap| ap.xinmo.seized_body && ap.xinmo.masquerade >= 35))
    {
        return true;
    }
    if let Some(body) = world.get::<Body>(entity)
        && body.equipped().any(|it| {
            world
                .get::<ItemKind>(it)
                .is_some_and(|k| matches!(k.0.as_str(), "veil_cloak_talisman" | "bamboo_hat"))
        })
    {
        return true;
    }
    if crate::skills::skill_level(world, entity, crate::skills::SkillId::BreathStealth) >= 3
        || world.get::<ThreePaths>(entity).is_some_and(|p| p.soul_stage >= 2)
        || crate::dongfu::has_active_illusion_veil(world)
    {
        return true;
    }
    if let (Some(my_pos), Some(my_id)) = (world.get::<GridPos>(entity), world.get::<StableId>(entity)) {
        for er in world.iter_entities() {
            if let (Some(c), Some(cp)) = (er.get::<Companion>(), er.get::<GridPos>())
                && c.leader == my_id.0
                && er.get::<Dead>().is_none()
                && er.get::<NonHumanState>().is_none()
                && my_pos.chebyshev(*cp) <= 5
            {
                return true;
            }
        }
    }
    false
}

/// `(max_hp_bonus, speed_bonus, melee_dmg_bonus, accuracy_bonus, armor_bonus)` from active species state.
pub fn stat_modifiers_for(world: &World, e: Entity) -> (i32, i32, i32, i32, i32) {
    let Some(st) = world.get::<NonHumanState>(e) else {
        return (0, 0, 0, 0, 0);
    };
    match st.species {
        PlayableSpecies::Human => (0, 0, 0, 0, 0),
        PlayableSpecies::SpiritBeast => {
            if st.human_form {
                (0, 0, 1, 2, 0)
            } else {
                (2, 10, 3, 4, 0)
            }
        }
        PlayableSpecies::SwordSpirit => {
            let edge = (st.metal_absorbed / 25) as i32;
            let guard = (st.metal_absorbed / 50) as i32;
            let integrity_pen = if st.blade_integrity < 30 { -2 } else { 0 };
            (0, 5, edge + integrity_pen, 6, guard)
        }
        PlayableSpecies::YinGhost => (st.stitched_hp, 0, 1, 0, 1),
        PlayableSpecies::PlantSpirit => {
            if st.rooted {
                (4, -20, 0, 0, 2)
            } else {
                (0, 0, 0, 0, 0)
            }
        }
        PlayableSpecies::BronzeAutomaton => {
            if st.furnace_fuel > 0 {
                (4, 0, 2, 10, 2)
            } else {
                (0, -10, 0, 0, 1)
            }
        }
        PlayableSpecies::HeartDemon => (0, 5, 2, 4, 0),
    }
}

/// Extra growth step granted to `SpiritCrop` tiles when a rooted Plant Spirit nurtures them nearby.
pub fn plant_growth_boost_at(world: &World, crop_pos: GridPos) -> i32 {
    let any_rooted = world.iter_entities().any(|er| {
        er.get::<Dead>().is_none()
            && er.get::<NonHumanState>().is_some_and(|s| s.species == PlayableSpecies::PlantSpirit && s.rooted)
            && er.get::<GridPos>().is_some_and(|p| p.chebyshev(crop_pos) <= 3)
    });
    i32::from(any_rooted)
}

fn find_entity_by_stable(world: &World, stable: u64) -> Option<Entity> {
    world
        .iter_entities()
        .find(|e| e.get::<StableId>().is_some_and(|s| s.0 == stable) && e.get::<Dead>().is_none())
        .map(|e| e.id())
}

/// Keep Sword Spirit riding position & Plant Spirit unrooting in sync after movement/action.
pub fn on_actor_acted(world: &mut World, actor: Entity, prev_pos: GridPos) {
    let cur_pos = world.get::<GridPos>(actor).copied();
    let moved = cur_pos.is_some_and(|p| p != prev_pos);
    let unrooted = {
        let Some(mut st) = world.get_mut::<NonHumanState>(actor) else { return };
        if st.species == PlayableSpecies::PlantSpirit && moved && st.rooted {
            st.rooted = false;
            true
        } else {
            false
        }
    };
    if unrooted {
        crate::cultivation::recompute_stats(world, actor);
        push_log(world, "You pull your roots free from the earth as you stride forward.");
        return;
    }
    let Some(st) = world.get::<NonHumanState>(actor) else { return };
    if st.species == PlayableSpecies::SwordSpirit
        && st.riding_wielder
        && moved
        && let (Some(wid), Some(npos)) = (st.bonded_wielder, cur_pos)
    {
        if let Some(we) = find_entity_by_stable(world, wid) {
            if let Ok(mut wem) = world.get_entity_mut(we) {
                wem.insert((npos, AutoTravel(None)));
            }
        } else if let Some(mut st2) = world.get_mut::<NonHumanState>(actor) {
            st2.riding_wielder = false;
            st2.bonded_wielder = None;
        }
    }
}

/// Per-tick maintenance for non-human players: Huaxing upkeep, Plant photosynthesis,
/// Jiangshi midday sunlight vs. nocturnal Yin, Sword Spirit counter-slash, and settlement veil gating.
pub fn tick_species(world: &mut World) {
    let ticks = world.resource::<GameTime>().ticks;
    let in_ow = world.resource::<WorldState>().in_overworld_map;
    let floor = world.resource::<Dungeon>().floor;

    let nh_entities: Vec<(Entity, GridPos)> = {
        let mut q = world.query_filtered::<(Entity, &GridPos), (With<NonHumanState>, Without<Dead>)>();
        q.iter(world).map(|(e, p)| (e, *p)).collect()
    };

    for (e, pos) in nh_entities {
        let Some(mut st) = world.get::<NonHumanState>(e).cloned() else { continue };
        let is_player = world.get::<DirectPlayerControl>(e).is_some();

        // Decay temporary Huaxing disguise pills cleanly.
        if st.disguise_turns > 0 {
            st.disguise_turns -= 1;
            if st.disguise_turns == 0 && is_player {
                push_log(world, "Your Huaxing disguise pill's mirage fades away.");
            }
        }

        match st.species {
            PlayableSpecies::SpiritBeast => {
                if st.human_form && ticks.is_multiple_of(12) {
                    let core_ord = world.resource::<ContentRegistry>().realms.get("core_formation").map_or(4, |r| r.order);
                    let ord = world
                        .get::<Cultivation>(e)
                        .and_then(|c| world.resource::<ContentRegistry>().realms.get(&c.realm))
                        .map_or(0, |r| r.order);
                    if ord < core_ord {
                        let ok = world.get_mut::<Qi>(e).is_some_and(|mut q| {
                            if q.current >= 1 {
                                q.current -= 1;
                                true
                            } else {
                                false
                            }
                        });
                        if !ok {
                            st.human_form = false;
                            if let Some(mut app) = world.get_mut::<Appearance>(e) {
                                app.sprite = Some(PlayableSpecies::SpiritBeast.default_sprite().to_string());
                            }
                            if is_player {
                                push_log(world, "Your qi runs dry — your Huaxing human guise snaps back into Yao form!");
                            }
                        }
                    }
                }
            }
            PlayableSpecies::SwordSpirit => {
                if st.riding_wielder
                    && let Some(wid) = st.bonded_wielder
                    && ticks.is_multiple_of(4)
                {
                    if let Some(we) = find_entity_by_stable(world, wid) {
                        if let Some(wpos) = world.get::<GridPos>(we).copied() {
                            // Strike adjacent hostiles automatically with autonomous flying-sword arc!
                            let my_fac = world.get::<Faction>(e).map_or_else(String::new, |f| f.0.clone());
                            let target = world
                                .iter_entities()
                                .filter(|cand| {
                                    cand.id() != e
                                        && cand.id() != we
                                        && cand.contains::<HostileAi>()
                                        && cand.get::<Dead>().is_none()
                                        && cand.get::<Faction>().is_some_and(|f| f.0 != my_fac)
                                        && cand.get::<GridPos>().is_some_and(|gp| gp.chebyshev(wpos) <= 1)
                                })
                                .map(|c| c.id())
                                .next();
                            if let Some(t) = target
                                && st.blade_integrity > 5
                            {
                                st.blade_integrity = st.blade_integrity.saturating_sub(1);
                                let dmg = 3 + (st.metal_absorbed / 20) as i32;
                                let (tname, _) = label(world, t);
                                push_log_seen(world, &[e, t], format!("Your spirit blade flashes past {tname} (-{dmg} HP)!"));
                                world.resource_mut::<EventQueue>().push(SimEvent::Damage {
                                    target: t,
                                    source: Some(e),
                                    amount: dmg,
                                });
                            }
                        }
                    } else {
                        st.riding_wielder = false;
                        st.bonded_wielder = None;
                        if is_player {
                            push_log(world, "Your bonded wielder fell — you hover free in spirit-blade form!");
                        }
                    }
                }
            }
            PlayableSpecies::YinGhost => {
                let tod = world.resource::<GameTime>().time_of_day();
                let shaded = {
                    let has_hat = world.get::<Body>(e).is_some_and(|b| {
                        b.equipped().any(|it| {
                            world
                                .get::<ItemKind>(it)
                                .is_some_and(|k| matches!(k.0.as_str(), "bamboo_hat" | "veil_cloak_talisman"))
                        })
                    });
                    has_hat || crate::dongfu::evaluate_feng_shui(world, pos).enclosed
                };
                if floor == 0 && !in_ow && matches!(tod, TimeOfDay::Day) && !shaded {
                    if ticks.is_multiple_of(12) {
                        if is_player {
                            push_log(world, "Harsh midday sun blisters your Jiangshi flesh (-1 HP; find shade, cave, or bamboo hat)!");
                        }
                        world.resource_mut::<EventQueue>().push(SimEvent::Damage {
                            target: e,
                            source: None,
                            amount: 1,
                        });
                    }
                } else if (floor > 0 || matches!(tod, TimeOfDay::Night | TimeOfDay::Dusk)) && ticks.is_multiple_of(10) {
                    if let Some(mut h) = world.get_mut::<Health>(e) {
                        h.current = (h.current + 1).min(h.max);
                    }
                    if let Some(mut q) = world.get_mut::<Qi>(e) {
                        q.current = (q.current + 2).min(q.max);
                    }
                }
            }
            PlayableSpecies::PlantSpirit => {
                if st.rooted && ticks.is_multiple_of(6) {
                    if let Some(mut h) = world.get_mut::<Health>(e) {
                        h.current = (h.current + 2).min(h.max);
                    }
                    if let Some(mut q) = world.get_mut::<Qi>(e) {
                        q.current = (q.current + 2).min(q.max);
                    }
                }
            }
            PlayableSpecies::BronzeAutomaton => {
                if st.furnace_fuel > 0 && ticks.is_multiple_of(16) {
                    let in_fight = world
                        .iter_entities()
                        .any(|c| c.contains::<HostileAi>() && c.get::<Dead>().is_none() && c.get::<GridPos>().is_some_and(|p| p.chebyshev(pos) <= 4));
                    if in_fight {
                        st.furnace_fuel -= 1;
                    }
                }
            }
            PlayableSpecies::Human | PlayableSpecies::HeartDemon => {}
        }

        // Write updated NonHumanState before disguise patrol check.
        if let Some(mut dst) = world.get_mut::<NonHumanState>(e) {
            *dst = st.clone();
        }

        // Orthodox settlement reaction when undisguised on floor 0.
        if is_player
            && st.species != PlayableSpecies::Human
            && floor == 0
            && !in_ow
            && ticks > 0
            && ticks.is_multiple_of(15)
        {
            let site_info = {
                let ws = world.resource::<WorldState>();
                if ws.overworld_pos.is_none() {
                    ws.sites.get(ws.current_site as usize).and_then(|s| {
                        matches!(
                            s.kind,
                            SiteKind::Village | SiteKind::MarketTown | SiteKind::ImperialCapital | SiteKind::Sect
                        )
                            .then(|| (s.id, s.name.clone(), s.faction.clone()))
                    })
                } else {
                    None
                }
            };
            if let Some((sid, sname, sfac)) = site_info {
                if is_socially_disguised(world, e) {
                    if st.warned_at_site.is_some()
                        && let Some(mut dst) = world.get_mut::<NonHumanState>(e)
                    {
                        dst.warned_at_site = None;
                    }
                } else {
                    let nearby_witness = world
                        .iter_entities()
                        .filter(|c| {
                            c.id() != e
                                && c.contains::<NeutralAi>()
                                && c.get::<Dead>().is_none()
                                && c.get::<Companion>().is_none()
                                && c.get::<Faction>().is_some_and(|f| f.0 == sfac)
                                && c.get::<GridPos>().is_some_and(|p| p.chebyshev(pos) <= 7)
                        })
                        .map(|c| c.id())
                        .next();
                    if let Some(guard) = nearby_witness {
                        if st.warned_at_site != Some(sid) {
                            if let Some(mut dst) = world.get_mut::<NonHumanState>(e) {
                                dst.warned_at_site = Some(sid);
                            }
                            push_log(
                                world,
                                format!(
                                    "Lookouts at {sname} gasp at your uncovered non-human aura! Equip a Veil Cloak, shift form, or leave immediately!"
                                ),
                            );
                        } else {
                            crate::social::add_reputation(world, &sfac, -4);
                            let (gname, _) = label(world, guard);
                            if let Ok(mut em) = world.get_entity_mut(guard) {
                                em.remove::<NeutralAi>().insert(HostileAi);
                            }
                            push_log(
                                world,
                                format!("{} cries 'Slay the monster!' as your undisguised form triggers panic at {sname}!", capitalize(&gname)),
                            );
                        }
                    }
                }
            }
        }
    }
}

pub fn equip_is_metal(world: &World, item: Entity) -> bool {
    let Some(ik) = world.get::<ItemKind>(item) else { return false };
    let Some(def) = world.resource::<ContentRegistry>().items.get(&ik.0) else { return false };
    matches!(def.material.as_str(), "iron" | "bronze" | "copper" | "stone")
        || matches!(def.id.as_str(), "spirit_iron_ore" | "rusted_jian" | "notched_dao" | "spirit_iron_jian" | "heavy_iron_halberd")
}

pub fn item_is_automaton_fuel(world: &World, item: Entity) -> Option<(u32, i32)> {
    let ik = world.get::<ItemKind>(item)?;
    match ik.0.as_str() {
        "spirit_stone" | "spirit_iron_ore" => Some((45, 18)),
        "mid_spirit_stone" | "earth_fire_essence" | "beast_core" => Some((90, 32)),
        "high_spirit_stone" => Some((160, 60)),
        "immortal_spirit_jade" => Some((300, 120)),
        _ => None,
    }
}

impl crate::sim::Simulation {
    pub(crate) fn player_readonly(&self) -> Option<Entity> {
        let mut out: Option<(u64, Entity)> = None;
        for e in self.world().iter_entities() {
            if e.contains::<DirectPlayerControl>()
                && let Some(id) = e.get::<StableId>()
                && out.is_none_or(|(best, _)| id.0 < best)
            {
                out = Some((id.0, e.id()));
            }
        }
        out.map(|(_, e)| e)
    }

    pub fn player_species(&self) -> PlayableSpecies {
        self.player_readonly()
            .map_or(PlayableSpecies::Human, |p| species_of(self.world(), p))
    }

    pub fn non_human_state(&self) -> Option<&NonHumanState> {
        let p = self.player_readonly()?;
        self.world().get::<NonHumanState>(p)
    }

    pub fn metallic_inventory_items(&self) -> Vec<(Entity, String)> {
        let Some(p) = self.player_readonly() else { return Vec::new() };
        let Some(inv) = self.world().get::<Inventory>(p) else { return Vec::new() };
        inv.items
            .iter()
            .copied()
            .filter(|&it| equip_is_metal(self.world(), it))
            .map(|it| (it, crate::items::display_name(self.world(), it)))
            .collect()
    }

    pub fn fuel_inventory_items(&self) -> Vec<(Entity, String)> {
        let Some(p) = self.player_readonly() else { return Vec::new() };
        let Some(inv) = self.world().get::<Inventory>(p) else { return Vec::new() };
        inv.items
            .iter()
            .copied()
            .filter(|&it| item_is_automaton_fuel(self.world(), it).is_some())
            .map(|it| (it, crate::items::display_name(self.world(), it)))
            .collect()
    }

    pub fn toggle_species_form(&mut self) -> Result<String, String> {
        self.toggle_species_form_inner(true)
    }

    pub(crate) fn toggle_species_form_inner(&mut self, record: bool) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        let Some(st) = self.world().get::<NonHumanState>(p).cloned() else {
            return Err("Only non-human species can shift form or root.".to_string());
        };
        let msg = match st.species {
            PlayableSpecies::SpiritBeast => {
                let req_ord = self.content().realms.get("foundation_establishment").map_or(3, |r| r.order);
                let cur_ord = self
                    .world()
                    .get::<Cultivation>(p)
                    .and_then(|c| self.content().realms.get(&c.realm))
                    .map_or(0, |r| r.order);
                if !st.human_form && cur_ord < req_ord && st.disguise_turns == 0 {
                    return Err("Huaxing human transformation requires Foundation Establishment (or a Huaxing Veil Pill)!".to_string());
                }
                let next = !st.human_form;
                if next && self.world().get::<Qi>(p).is_none_or(|q| q.current < 1) {
                    return Err("Need at least 1 Qi to weave Huaxing human form.".to_string());
                }
                if let Some(mut dst) = self.world_mut().get_mut::<NonHumanState>(p) {
                    dst.human_form = next;
                }
                if let Some(mut app) = self.world_mut().get_mut::<Appearance>(p) {
                    app.sprite = Some(if next { "wanderer" } else { PlayableSpecies::SpiritBeast.default_sprite() }.to_string());
                }
                crate::cultivation::recompute_stats(self.world_mut(), p);
                if next {
                    "Mist swirls around your Yaodan — you condense a human Huaxing guise!".to_string()
                } else {
                    "You release your Huaxing guise and bare your feral spirit-beast claws!".to_string()
                }
            }
            PlayableSpecies::PlantSpirit => {
                if self.in_overworld_map() {
                    return Err("Enter a local tile (>) before taking root.".to_string());
                }
                let next = !st.rooted;
                if let Some(mut dst) = self.world_mut().get_mut::<NonHumanState>(p) {
                    dst.rooted = next;
                }
                crate::cultivation::recompute_stats(self.world_mut(), p);
                if next {
                    "Your tendrils sink deep into the soil, drinking dew and nourishing nearby herbs (+regen & 2x herb growth)!".to_string()
                } else {
                    "You draw your roots back from the earth.".to_string()
                }
            }
            PlayableSpecies::SwordSpirit => {
                if st.riding_wielder {
                    return self.detach_wielder_inner(record);
                }
                if let Some(wid) = st.bonded_wielder {
                    if let Some(we) = find_entity_by_stable(self.world(), wid)
                        && let (Some(ppos), Some(wpos)) = (self.world().get::<GridPos>(p).copied(), self.world().get::<GridPos>(we).copied())
                        && ppos.chebyshev(wpos) <= 2
                    {
                        if let Some(mut dst) = self.world_mut().get_mut::<NonHumanState>(p) {
                            dst.riding_wielder = true;
                        }
                        if let Ok(mut pem) = self.world_mut().get_entity_mut(p) {
                            pem.insert(wpos);
                        }
                        self.refresh_vision();
                        "You flash back into your bonded wielder's palm!".to_string()
                    } else {
                        return Err("Move beside your bonded wielder to ride in their grip.".to_string());
                    }
                } else {
                    return Err("Right-click a friendly NPC to forge Sword-Wielder Symbiosis first.".to_string());
                }
            }
            _ => return Err("This species does not toggle an alternate form.".to_string()),
        };
        if record {
            self.push_replay(ReplayCommand::ToggleSpeciesForm);
        }
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn devour_metal_item(&mut self, item: Entity) -> Result<String, String> {
        self.devour_metal_inner(item, true)
    }

    pub(crate) fn devour_metal_inner(&mut self, item: Entity, record: bool) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::SwordSpirit {
            return Err("Only a Sword Spirit (Qi Ling) can devour metal directly.".to_string());
        }
        let item_sid = self.world().get::<StableId>(item).map_or(0, |s| s.0);
        let in_bag = self.world().get::<Inventory>(p).is_some_and(|inv| inv.items.contains(&item));
        if !in_bag || !equip_is_metal(self.world(), item) {
            return Err("Select an unequipped metallic weapon or ore in your pack.".to_string());
        }
        let item_name = crate::items::display_name(self.world(), item);
        let val = self
            .world()
            .get::<ItemKind>(item)
            .and_then(|k| self.content().items.get(&k.0))
            .map_or(20, |d| d.value.max(15));
        let gain_int = ((val / 4) as u8).clamp(25, 65);
        let gain_abs = (val / 3).max(8);

        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(p)
            && let Some(idx) = inv.items.iter().position(|&e| e == item)
        {
            inv.items.remove(idx);
        }
        if let Ok(em) = self.world_mut().get_entity_mut(item) {
            em.despawn();
        }
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.blade_integrity = st.blade_integrity.saturating_add(gain_int).min(100);
            st.metal_absorbed = st.metal_absorbed.saturating_add(gain_abs);
        }
        crate::cultivation::recompute_stats(self.world_mut(), p);
        crate::skills::practice(self.world_mut(), p, crate::skills::SkillId::Swordplay, 2);
        crate::skills::practice(self.world_mut(), p, crate::skills::SkillId::SpiritForging, 2);
        if record {
            self.push_replay(ReplayCommand::DevourMetal(item_sid));
        }
        let (int, abs) = self
            .world()
            .get::<NonHumanState>(p)
            .map_or((100, 0), |s| (s.blade_integrity, s.metal_absorbed));
        let msg = format!("You refine and devour the {item_name} — Blade Integrity {int}%, Essence {abs}!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn bond_wielder(&mut self, npc: Entity) -> Result<String, String> {
        self.bond_wielder_inner(npc, true)
    }

    pub(crate) fn bond_wielder_inner(&mut self, npc: Entity, record: bool) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::SwordSpirit {
            return Err("Only a Sword Spirit can bond a mortal Wielder.".to_string());
        }
        if npc == p || self.world().get::<Dead>(npc).is_some() || self.world().get::<HostileAi>(npc).is_some() {
            return Err("Target must be a living non-hostile person.".to_string());
        }
        let (Some(ppos), Some(npos)) = (self.world().get::<GridPos>(p).copied(), self.world().get::<GridPos>(npc).copied()) else {
            return Err("No valid position.".to_string());
        };
        if ppos.chebyshev(npos) > 1 {
            return Err("Hover beside a willing wielder first.".to_string());
        }
        let (Some(psid), Some(nsid)) = (self.world().get::<StableId>(p).copied(), self.world().get::<StableId>(npc).copied()) else {
            return Err("Missing stable id.".to_string());
        };
        let nname = label(self.world(), npc).0;
        let power_bonus = self
            .world()
            .get::<NonHumanState>(p)
            .map_or(3, |s| 3 + (s.metal_absorbed / 30) as i32);

        if let Some(mut c) = self.world_mut().get_mut::<Combat>(npc) {
            c.damage.min += power_bonus;
            c.damage.max += power_bonus + 1;
            c.accuracy = (c.accuracy + 12).min(100);
            c.armor += 2;
        }
        if let Ok(mut em) = self.world_mut().get_entity_mut(npc) {
            em.remove::<(NeutralAi, Home)>().insert(Companion { leader: psid.0 });
        }
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.bonded_wielder = Some(nsid.0);
            st.riding_wielder = true;
        }
        if let Ok(mut pem) = self.world_mut().get_entity_mut(p) {
            pem.insert(npos);
        }
        {
            let mut graph = self.world_mut().resource_mut::<SocialGraph>();
            graph.bond(psid, nsid, crate::social::Bond::Friend);
        }
        crate::social::remember(self.world_mut(), npc, p, "attuned to sentient sword", 25, true);
        self.refresh_vision();
        if record {
            self.push_replay(ReplayCommand::BondWielder(nsid.0));
        }
        let msg = format!(
            "Sword-Spirit Symbiosis! You settle cleanly into {}'s grip (+{power_bonus} wielder damage, +autonomous guard)!",
            capitalize(&nname)
        );
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn detach_wielder(&mut self) -> Result<String, String> {
        self.detach_wielder_inner(true)
    }

    pub(crate) fn detach_wielder_inner(&mut self, record: bool) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::SwordSpirit {
            return Err("Only a Sword Spirit rides a Wielder.".to_string());
        }
        let ppos = self.player_pos().ok_or("Nowhere to hover.")?;
        let (was_riding, wid) = self
            .world()
            .get::<NonHumanState>(p)
            .map_or((false, None), |s| (s.riding_wielder, s.bonded_wielder));
        if !was_riding {
            return Err("You are already hovering solo.".to_string());
        }
        let free = self.nearest_free_cell_except(ppos.step(Direction::E), &[p]).unwrap_or(ppos);
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.riding_wielder = false;
        }
        if let Some(w) = wid.and_then(|id| find_entity_by_stable(self.world(), id))
            && let Ok(mut wem) = self.world_mut().get_entity_mut(w)
        {
            wem.insert(ppos);
        }
        if let Ok(mut pem) = self.world_mut().get_entity_mut(p) {
            pem.insert(free);
        }
        self.refresh_vision();
        if record {
            self.push_replay(ReplayCommand::DetachWielder);
        }
        let msg = "You spring from your wielder's scabbard and hover free in solo sword-flight!".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn wielder_whisper_dao(&mut self) -> Result<String, String> {
        self.wielder_whisper_dao_inner(true)
    }

    pub(crate) fn wielder_whisper_dao_inner(&mut self, record: bool) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::SwordSpirit {
            return Err("Only a Sword Spirit can whisper sword-Dao to a Wielder.".to_string());
        }
        let wid = self
            .world()
            .get::<NonHumanState>(p)
            .and_then(|s| s.bonded_wielder)
            .ok_or("Bond an NPC Wielder first.")?;
        let we = find_entity_by_stable(self.world(), wid).ok_or("Your bonded Wielder is not nearby.")?;
        let paid = self.world_mut().get_mut::<Qi>(p).is_some_and(|mut q| {
            if q.current >= 3 {
                q.current -= 3;
                true
            } else {
                false
            }
        });
        if !paid {
            return Err("Need 3 Qi to transmit Sword-Dao insight.".to_string());
        }
        if let Some(mut h) = self.world_mut().get_mut::<Health>(we) {
            h.current = (h.current + 6).min(h.max);
        }
        if let Some(mut q) = self.world_mut().get_mut::<Qi>(we) {
            q.current = (q.current + 6).min(q.max);
        }
        crate::social::remember(self.world_mut(), we, p, "imparted sword-dao", 8, true);
        crate::cultivation::gain_soul_exp(self.world_mut(), p, 8);
        if record {
            self.push_replay(ReplayCommand::WhisperWielderDao);
        }
        let wname = label(self.world(), we).0;
        let msg = format!("You hum ancient sword-Dao into {}'s spirit-sea (+6 Wielder HP/Qi, +8 Soul exp)!", capitalize(&wname));
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn stitch_corpse_flesh(&mut self, corpse: Entity) -> Result<String, String> {
        self.stitch_corpse_inner(corpse, true)
    }

    pub(crate) fn stitch_corpse_inner(&mut self, corpse: Entity, record: bool) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::YinGhost {
            return Err("Only an awakened Yin Jiangshi can stitch corpses into their frame.".to_string());
        }
        if self.world().get::<Dead>(corpse).is_none() || self.world().get::<Corpse>(corpse).is_none() {
            return Err("Need an intact corpse nearby.".to_string());
        }
        let (Some(ppos), Some(cpos)) = (self.world().get::<GridPos>(p).copied(), self.world().get::<GridPos>(corpse).copied()) else {
            return Err("No valid corpse position.".to_string());
        };
        if ppos.chebyshev(cpos) > 1 {
            return Err("Stand beside the corpse to stitch its tendons.".to_string());
        }
        let csid = self.world().get::<StableId>(corpse).map_or(0, |s| s.0);
        let cname = label(self.world(), corpse).0;
        if let Ok(em) = self.world_mut().get_entity_mut(corpse) {
            em.despawn();
        }
        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.stitched_hp = (st.stitched_hp + 3).min(24);
        }
        let _ = crate::meridians::mend_limbs(self.world_mut(), p, 1);
        let _ = crate::meridians::mend(self.world_mut(), p, 1);
        crate::cultivation::recompute_stats(self.world_mut(), p);
        if let Some(mut h) = self.world_mut().get_mut::<Health>(p) {
            h.current = (h.current + 12).min(h.max);
        }
        crate::cultivation::add_heart_demon(self.world_mut(), p, 4, -5);
        if record {
            self.push_replay(ReplayCommand::StitchCorpse(csid));
        }
        let msg = format!("You graft {cname}'s sinews into your Jiangshi frame (+12 HP, +3 max HP cap, limb mended)!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn stoke_chest_furnace(&mut self, item: Entity) -> Result<String, String> {
        self.stoke_furnace_inner(Some(item), true)
    }

    pub fn stoke_chest_furnace_from_pouch(&mut self) -> Result<String, String> {
        self.stoke_furnace_inner(None, true)
    }

    pub(crate) fn stoke_furnace_inner(&mut self, item: Option<Entity>, record: bool) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::BronzeAutomaton {
            return Err("Only a Bronze Automaton operates an internal Chest Core-Furnace.".to_string());
        }
        let (fuel_gain, qi_gain, label_used, item_sid) = match item {
            Some(it) => {
                let in_bag = self.world().get::<Inventory>(p).is_some_and(|inv| inv.items.contains(&it));
                let pair = item_is_automaton_fuel(self.world(), it);
                if !in_bag || pair.is_none() {
                    return Err("Pick a spirit stone, ore, beast core, or flame essence to stoke the furnace.".to_string());
                }
                let (fg, qg) = pair.unwrap();
                let name = crate::items::display_name(self.world(), it);
                let sid = self.world().get::<StableId>(it).map_or(0, |s| s.0);
                if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(p)
                    && let Some(idx) = inv.items.iter().position(|&e| e == it)
                {
                    inv.items.remove(idx);
                }
                if let Ok(em) = self.world_mut().get_entity_mut(it) {
                    em.despawn();
                }
                (fg, qg, name, sid)
            }
            None => {
                let paid = self
                    .world_mut()
                    .get_mut::<Wallet>(p)
                    .is_some_and(|mut w| w.spend(CurrencyKind::SpiritStone, 1));
                if !paid {
                    return Err("Carry a spirit stone in pack or pouch to stoke your Chest Core-Furnace.".to_string());
                }
                (45, 20, "spirit stone from pouch".to_string(), 0)
            }
        };

        if let Some(mut st) = self.world_mut().get_mut::<NonHumanState>(p) {
            st.furnace_fuel = st.furnace_fuel.saturating_add(fuel_gain);
        }
        let _ = crate::meridians::mend_limbs(self.world_mut(), p, 1);
        crate::cultivation::recompute_stats(self.world_mut(), p);
        if let Some(mut q) = self.world_mut().get_mut::<Qi>(p) {
            q.current = (q.current + qi_gain).min(q.max);
        }
        if let Some(mut h) = self.world_mut().get_mut::<Health>(p) {
            h.current = (h.current + 10).min(h.max);
        }
        if record {
            self.push_replay(ReplayCommand::StokeFurnace(item_sid));
        }
        let fuel = self.world().get::<NonHumanState>(p).map_or(0, |s| s.furnace_fuel);
        let msg = format!("Chest furnace roars on {label_used} (+{fuel_gain} fuel -> {fuel}, +{qi_gain} Qi, +10 HP)!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn species_phase_step(&mut self, dir: Direction) -> Result<String, String> {
        self.phase_step_inner(dir, true)
    }

    pub(crate) fn phase_step_inner(&mut self, dir: Direction, record: bool) -> Result<String, String> {
        let p = self.player().ok_or("No active protagonist.")?;
        if species_of(self.world(), p) != PlayableSpecies::YinGhost {
            return Err("Only a Yin Ghost / Jiangshi can phase through solid barriers.".to_string());
        }
        if self.in_overworld_map() {
            return Err("Step down onto a local map before phasing through walls.".to_string());
        }
        let pos = self.player_pos().ok_or("No position.")?;
        let mid = pos.step(dir);
        let dest = mid.step(dir);
        let (w, h) = (self.tile_map().width(), self.tile_map().height());
        if mid.x <= 0 || mid.y <= 0 || mid.x >= w - 1 || mid.y >= h - 1 || !self.tile_map().in_bounds(dest) {
            return Err("Outer world boundaries resist ghost phasing.".to_string());
        }
        if !self.tile_map().is_walkable(dest) {
            return Err("Solid bedrock lies beyond that wall — you need open floor on the far side.".to_string());
        }
        let blocked = self.entity_views().into_iter().any(|v| v.is_creature && !v.dead && v.pos == dest);
        if blocked {
            return Err("Something stands directly on the landing tile.".to_string());
        }
        let sealed = {
            let sid = self.world().get::<StableId>(p).map_or(0, |s| s.0);
            let reg = self.world().resource::<ContentRegistry>();
            self.world().iter_entities().any(|er| {
                let Some(fpos) = er.get::<GridPos>() else { return false };
                let Some(pf) = er.get::<PlacedFormation>() else { return false };
                let Some(def) = reg.formations.get(&pf.def_id) else { return false };
                def.kind == crate::content::FormationKind::SealingArray
                    && pf.owner_id != sid
                    && pf.spirit_stones > 0
                    && pos.chebyshev(*fpos) <= def.radius
                    && dest.chebyshev(*fpos) > def.radius
            })
        };
        if sealed {
            return Err("An active Sealing Array bars ghost phasing across its boundary!".to_string());
        }
        let paid = self.world_mut().get_mut::<Qi>(p).is_some_and(|mut q| {
            if q.current >= 2 {
                q.current -= 2;
                true
            } else {
                false
            }
        });
        if !paid {
            return Err("Need 2 Qi to phase through stone or closed doors.".to_string());
        }
        if let Ok(mut pem) = self.world_mut().get_entity_mut(p) {
            pem.insert((dest, AutoTravel(None)));
        }
        self.refresh_vision();
        if record {
            self.push_replay(ReplayCommand::GhostPhase(dir));
        }
        let msg = "Yin mist dissolves your frame — you drift straight through the barrier!".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Install an auxiliary bronze arm pair (up to 6 hands/arms total) on a Bronze Automaton.
    pub(crate) fn install_bronze_arm(world: &mut World, actor: Entity) -> Result<(), String> {
        let slot_num = {
            let Some(mut st) = world.get_mut::<NonHumanState>(actor) else {
                return Err("Only a Sundered Bronze Automaton can bolt on extra war-arms.".to_string());
            };
            if st.species != PlayableSpecies::BronzeAutomaton {
                return Err("Only a Sundered Bronze Automaton can bolt on extra war-arms.".to_string());
            }
            if st.extra_arms_installed >= 2 {
                return Err("Your shoulder rack already holds the maximum six bronze arms!".to_string());
            }
            let s = 5 + st.extra_arms_installed;
            st.extra_arms_installed += 1;
            s
        };
        if let Some(mut body) = world.get_mut::<Body>(actor) {
            body.parts.push(BodyPart {
                id: format!("aux_hand_{slot_num}"),
                name: format!("auxiliary hand #{slot_num}"),
                kind: "hand".to_string(),
                internal: false,
                condition: PartCondition::Healthy,
                equipped: None,
            });
            body.parts.push(BodyPart {
                id: format!("aux_arm_{slot_num}"),
                name: format!("auxiliary bronze arm #{slot_num}"),
                kind: "arm".to_string(),
                internal: false,
                condition: PartCondition::Healthy,
                equipped: None,
            });
        }
        Ok(())
    }
}

pub fn tick_species_world_idle_safe(_world: &mut World, _actor: Entity, _outcome: &TurnOutcome) {}
