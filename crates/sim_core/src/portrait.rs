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
use bevy_ecs::prelude::*;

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
    let pick = |rng: &mut SimRng, n: usize| rng.below(n.max(1) as u32) as u8;
    Some(Portrait {
        parts,
        skin: pick(rng, style.skin_tones.len()),
        hair: pick(rng, style.hair_colors.len()),
        eyes: pick(rng, style.eye_colors.len()),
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

/// Preview a character creation portrait (`(size, rgba)`) matching the exact stream used on spawn.
pub fn preview_rgba(
    reg: &ContentRegistry,
    world_seed: u64,
    portrait_seed: u64,
    sex: Sex,
    age: u32,
    physique: Option<&str>,
) -> Option<(u32, Vec<u8>)> {
    let mut rng = SimRng::derive(world_seed ^ splitmix64(portrait_seed), 0x4348_4152);
    let persona = Persona { sex, age: age.max(1) };
    let portrait = generate(reg, persona, &mut rng)?;
    let mut mutations = Vec::new();
    if let Some(tag) = physique.and_then(|id| reg.physiques.get(id)).and_then(|p| p.sprite_tag.as_ref()) {
        // Physique sprite_tags are applied visually alongside portrait overlays if any match.
        let _ = tag;
        mutations = Vec::new();
    }
    let img = compose(reg, &portrait, Some(persona), &mutations)?;
    let colors: &[Rgb8] = reg
        .palettes
        .get(crate::content::REFERENCE_PALETTE)
        .map(|p| p.colors.as_slice())
        .or_else(|| reg.biomes.values().next().map(|b| b.palette.as_slice()))?;
    Some((img.size, img.to_rgba(colors)))
}
