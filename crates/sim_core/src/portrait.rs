//! Portraits: layered pixel-art faces generated from `portrait_part` content.
//!
//! The simulation only decides *which* parts and colors a person has ([`Portrait`]) and
//! composes them into palette indices; turning indices into a texture is the client's job.
//! Deviation mutations add overlay layers when an overlay part exists for them; the UI always
//! shows the mutation badge as well, so a missing overlay never hides information.

use crate::components::{Mutations, Persona, Portrait, Sex, StableId};
use crate::content::{ContentRegistry, PortraitPartDef, PortraitSlot, PortraitStyleDef, Rgb8, SexFilter};
use crate::rng::{SimRng, splitmix64, streams};
use crate::sim::Simulation;
use crate::species::PlayableSpecies;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

/// Explicit per-slot and color-ramp overrides chosen in the 18-layer Character Portrait Creator.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PortraitOverride {
    /// Part IDs ordered by [`PortraitSlot::GENERATED`] (empty string keeps generated default).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slot_parts: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hair: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eyes: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eyes_right: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<u8>,
}

/// A composed portrait: `size * size` palette slots (`None` = transparent), row-major.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortraitImage {
    pub size: u32,
    pub pixels: Vec<Option<u8>>,
}

impl PortraitImage {
    /// RGBA bytes using the portrait palette (transparent pixels are fully transparent).
    pub fn to_rgba(&self, palette: &[Rgb8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.pixels.len() * 4);
        for px in &self.pixels {
            match px.and_then(|i| palette.get(i as usize)) {
                Some(c) => out.extend([c.r, c.g, c.b, 255]),
                None => out.extend([0, 0, 0, 0]),
            }
        }
        out
    }
}

/// The RNG for one person's appearance: depends only on the world seed and their stable id.
pub fn persona_rng(seed: u64, id: StableId) -> SimRng {
    SimRng::derive(seed ^ splitmix64(id.0.wrapping_mul(0x9e37_79b9_7f4a_7c15)), streams::PERSONA)
}

fn suits(part: &PortraitPartDef, persona: Persona) -> bool {
    let sex_ok = match part.sex {
        SexFilter::Any => true,
        SexFilter::Male => persona.sex == Sex::Male,
        SexFilter::Female => persona.sex == Sex::Female,
    };
    sex_ok && persona.age >= part.min_age && part.weight > 0
}

/// Roll a person's sex and age.
pub fn roll_persona(rng: &mut SimRng, age: crate::content::IntRange) -> Persona {
    let sex = if rng.chance(50) { Sex::Male } else { Sex::Female };
    let age = rng.range_inclusive(age.min.max(1), age.max.max(age.min.max(1))) as u32;
    Persona { sex, age }
}

/// Pick a part for every slot and a color from every ramp list.
pub fn generate(reg: &ContentRegistry, persona: Persona, rng: &mut SimRng) -> Option<Portrait> {
    let style = reg.portrait_style.as_ref()?;
    let mut parts = Vec::new();
    for slot in PortraitSlot::GENERATED {
        let options: Vec<&PortraitPartDef> =
            reg.portrait_parts.values().filter(|p| p.slot == slot && suits(p, persona)).collect();
        if let Some(part) = rng.pick_weighted(&options, |p| p.weight) {
            parts.push(part.id.clone());
        }
    }
    let human_skins = style.human_skin_count.unwrap_or(style.skin_tones.len()).min(style.skin_tones.len()).max(1);
    let pick = |rng: &mut SimRng, n: usize| rng.below(n.max(1) as u32) as u8;
    let eyes = pick(rng, style.eye_colors.len());
    let eyes_right = if style.eye_colors.len() > 1 && rng.chance(8) {
        let right = pick(rng, style.eye_colors.len());
        (right != eyes).then_some(right)
    } else {
        None
    };
    Some(Portrait {
        parts,
        skin: pick(rng, human_skins),
        hair: pick(rng, style.hair_colors.len()),
        eyes,
        eyes_right,
        cloth: pick(rng, style.cloth_colors.len()),
    })
}

fn role_slot(style: &PortraitStyleDef, portrait: &Portrait, persona: Option<Persona>, c: char) -> Option<u8> {
    let ramp = |list: &[[u8; 3]], i: u8| list.get(i as usize).or(list.first()).copied();
    let hair = if persona.is_some_and(|p| p.age >= style.elder_age) {
        Some(style.elder_hair)
    } else {
        ramp(&style.hair_colors, portrait.hair)
    };
    let skin = ramp(&style.skin_tones, portrait.skin);
    let cloth = ramp(&style.cloth_colors, portrait.cloth);
    Some(match c {
        'K' => style.outline,
        'W' => style.eye_white,
        'M' => style.lips,
        'E' => *style.eye_colors.get(portrait.eyes as usize).or(style.eye_colors.first())?,
        'e' => *style
            .eye_colors
            .get(portrait.eyes_right.unwrap_or(portrait.eyes) as usize)
            .or(style.eye_colors.first())?,
        'S' => skin?[0],
        's' => skin?[1],
        'H' => skin?[2],
        'R' => hair?[0],
        'r' => hair?[1],
        'h' => hair?[2],
        'C' => cloth?[0],
        'c' => cloth?[1],
        'A' => cloth?[2],
        _ => return None,
    })
}

/// Compose a portrait, back to front, plus overlays for the given mutations.
pub fn compose(reg: &ContentRegistry, portrait: &Portrait, persona: Option<Persona>, mutations: &[String]) -> Option<PortraitImage> {
    let style = reg.portrait_style.as_ref()?;
    let size = style.size;
    let mut pixels = vec![None; (size * size) as usize];
    let mut layers: Vec<&PortraitPartDef> = portrait.parts.iter().filter_map(|id| reg.portrait_parts.get(id)).collect();
    layers.extend(
        reg.portrait_parts
            .values()
            .filter(|p| p.slot == PortraitSlot::Overlay && p.mutation.as_ref().is_some_and(|m| mutations.contains(m))),
    );
    layers.sort_by_key(|p| p.slot);
    for part in layers {
        for (dy, row) in part.rows().iter().enumerate() {
            for (dx, c) in row.chars().enumerate() {
                if c == '.' {
                    continue;
                }
                let (x, y) = (part.x + dx as i32, part.y + dy as i32);
                if x < 0 || y < 0 || x >= size as i32 || y >= size as i32 {
                    continue;
                }
                let slot = part.legend.get(&c).copied().or_else(|| role_slot(style, portrait, persona, c));
                if let Some(slot) = slot {
                    pixels[(y as u32 * size + x as u32) as usize] = Some(slot);
                }
            }
        }
    }
    Some(PortraitImage { size, pixels })
}

impl Simulation {
    /// The composed portrait of a person (with deviation overlays), if they have one.
    pub fn portrait_image(&self, person: Entity) -> Option<PortraitImage> {
        let world = self.world();
        let portrait = world.get::<Portrait>(person)?;
        let persona = world.get::<Persona>(person).copied();
        let mutations = world.get::<Mutations>(person).map(|m| m.0.clone()).unwrap_or_default();
        compose(self.content(), portrait, persona, &mutations)
    }
}

/// Roll `count` compatible personality traits.
pub fn roll_traits(reg: &ContentRegistry, rng: &mut SimRng, count: usize) -> Vec<String> {
    let mut chosen: Vec<String> = Vec::new();
    for _ in 0..count {
        let options: Vec<&crate::content::TraitDef> = reg
            .traits
            .values()
            .filter(|t| {
                !chosen.contains(&t.id)
                    && !chosen.iter().any(|c| t.excludes.contains(c) || reg.traits.get(c).is_some_and(|o| o.excludes.contains(&t.id)))
            })
            .collect();
        match rng.pick_weighted(&options, |t| t.weight) {
            Some(t) => chosen.push(t.id.clone()),
            None => break,
        }
    }
    chosen
}

/// Roll a spirit root; cultivators (the protagonist) never roll a root that can't cultivate.
pub fn roll_spirit_root(reg: &ContentRegistry, rng: &mut SimRng, cultivator: bool) -> Option<String> {
    let options: Vec<&crate::content::SpiritRootDef> =
        reg.spirit_roots.values().filter(|r| !cultivator || r.progress_percent > 0).collect();
    rng.pick_weighted(&options, |r| r.weight).map(|r| r.id.clone())
}

/// Roll an innate physique or bloodline weighted by rarity.
pub fn roll_physique(reg: &ContentRegistry, rng: &mut SimRng) -> Option<String> {
    let options: Vec<&crate::content::PhysiqueDef> = reg.physiques.values().filter(|p| p.weight > 0).collect();
    rng.pick_weighted(&options, |p| p.weight).map(|p| p.id.clone())
}

/// Build a deterministic 11-layer portrait with optional species styling and explicit creator overrides.
pub fn build_custom_portrait(
    reg: &ContentRegistry,
    world_seed: u64,
    portrait_seed: u64,
    persona: Persona,
    species: PlayableSpecies,
    ovr: Option<&PortraitOverride>,
) -> Option<Portrait> {
    let style = reg.portrait_style.as_ref()?;
    let seed_basis = if portrait_seed != 0 { splitmix64(portrait_seed) } else { world_seed };
    let mut rng = SimRng::derive(seed_basis, 0x4348_4152);
    let mut portrait = generate(reg, persona, &mut rng)?;

    let mut set_slot_part = |slot: PortraitSlot, part_id: &str| {
        if reg.portrait_parts.get(part_id).is_some_and(|p| p.slot == slot)
            && let Some(idx) = PortraitSlot::GENERATED.iter().position(|&s| s == slot)
            && idx < portrait.parts.len()
        {
            portrait.parts[idx] = part_id.to_string();
        }
    };

    match species {
        PlayableSpecies::Human => {}
        PlayableSpecies::SpiritBeast => {
            set_slot_part(PortraitSlot::Headwear, "head_fox_ears");
        }
        PlayableSpecies::SwordSpirit => {
            if style.skin_tones.len() >= 7 {
                portrait.skin = 6;
            }
            set_slot_part(PortraitSlot::Mark, "mark_sword_sigil");
        }
        PlayableSpecies::YinGhost => {
            if style.skin_tones.len() >= 4 {
                portrait.skin = 3;
            }
            set_slot_part(PortraitSlot::Mark, "mark_jiangshi_talisman");
        }
        PlayableSpecies::PlantSpirit => {
            if style.skin_tones.len() >= 5 {
                portrait.skin = 4;
            }
            set_slot_part(PortraitSlot::Headwear, "head_lotus_crown");
        }
        PlayableSpecies::BronzeAutomaton => {
            if style.skin_tones.len() >= 6 {
                portrait.skin = 5;
            }
            set_slot_part(PortraitSlot::Headwear, "head_bronze_visor");
        }
        PlayableSpecies::HeartDemon => {
            if style.skin_tones.len() >= 5 {
                portrait.skin = 4;
            }
            set_slot_part(PortraitSlot::Mark, "mark_scar");
        }
    }

    if let Some(o) = ovr {
        for (idx, part_id) in o.slot_parts.iter().enumerate() {
            if !part_id.is_empty()
                && let Some(&slot) = PortraitSlot::GENERATED.get(idx)
            {
                set_slot_part(slot, part_id);
            }
        }
        if let Some(s) = o.skin {
            portrait.skin = s % style.skin_tones.len().max(1) as u8;
        }
        if let Some(h) = o.hair {
            portrait.hair = h % style.hair_colors.len().max(1) as u8;
        }
        if let Some(e) = o.eyes {
            portrait.eyes = e % style.eye_colors.len().max(1) as u8;
        }
        if let Some(er) = o.eyes_right {
            portrait.eyes_right = Some(er % style.eye_colors.len().max(1) as u8);
        }
        if let Some(c) = o.cloth {
            portrait.cloth = c % style.cloth_colors.len().max(1) as u8;
        }
    }

    Some(portrait)
}

/// Preview a character creation portrait (`(size, rgba)`) matching the exact stream used on spawn.
pub fn preview_rgba(
    reg: &ContentRegistry,
    world_seed: u64,
    portrait_seed: u64,
    sex: Sex,
    age: u32,
    physique: Option<&str>,
) -> Option<(u32, Vec<u8>)> {
    preview_custom_rgba(reg, world_seed, portrait_seed, sex, age, physique, PlayableSpecies::Human, None)
}

/// Preview a 11-layer custom/non-human portrait (`(size, rgba)`).
pub fn preview_custom_rgba(
    reg: &ContentRegistry,
    world_seed: u64,
    portrait_seed: u64,
    sex: Sex,
    age: u32,
    physique: Option<&str>,
    species: PlayableSpecies,
    ovr: Option<&PortraitOverride>,
) -> Option<(u32, Vec<u8>)> {
    let persona = Persona { sex, age: age.max(1) };
    let portrait = build_custom_portrait(reg, world_seed, portrait_seed, persona, species, ovr)?;
    let _ = physique;
    let mutations = Vec::new();
    let img = compose(reg, &portrait, Some(persona), &mutations)?;
    let colors: &[Rgb8] = reg
        .portrait_style
        .as_ref()
        .map(|s| s.palette.as_slice())
        .or_else(|| reg.palettes.get(crate::content::REFERENCE_PALETTE).map(|p| p.colors.as_slice()))
        .or_else(|| reg.biomes.values().next().map(|b| b.palette.as_slice()))?;
    Some((img.size, img.to_rgba(colors)))
}
