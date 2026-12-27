//! Portraits: layered pixel-art faces generated from `portrait_part` content (24-slot 96x96
//! modular engine with 8 recolor channels, `±6px` / `flip_x` transforms, Archetype Presets,
//! compact Share Codes, and 3-State Identity Rendering: Known Face / Masked Figure / Silhouette).
//!
//! The simulation only decides *which* parts and colors a person has ([`Portrait`]) and
//! composes them into palette indices; turning indices into a texture is the client's job.
//! Deviation mutations add overlay layers when an overlay part exists for them; the UI always
//! shows the mutation badge as well, so a missing overlay never hides information.

use crate::components::{
    Body, Companion, CreatureKind, DirectPlayerControl, Inventory, ItemInstance,
    Mutations, Persona, Portrait, PortraitTransform, Sex, StableId,
};
use crate::content::{ContentRegistry, PortraitPartDef, PortraitSlot, PortraitStyleDef, Rgb8, SexFilter};
use crate::grid::GridPos;
use crate::items::{display_name, item_def};
use crate::knowledge::{KNOW_INNER_HEART, effective_knowledge};
use crate::persona_stats::is_face_veiled;
use crate::rng::{SimRng, splitmix64, streams};
use crate::save::ReplayCommand;
use crate::sim::Simulation;
use crate::social::SocialGraph;
use crate::species::PlayableSpecies;
use crate::systems::push_log;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Explicit per-slot, 8-channel color-ramp, and transform overrides chosen in the
/// 24-layer Character Portrait Studio or mid-run Bronze Vanity Mirror.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PortraitOverride {
    /// Part IDs (ordered by `PortraitSlot::GENERATED`, or legacy 11/18-slot lists resolved by part ID).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slot_parts: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hair: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hair_sub: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eyes: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eyes_right: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloth: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ornament: Option<u8>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub transforms: BTreeMap<PortraitSlot, PortraitTransform>,
}

/// 3-State Identity Portrait visibility state for any NPC inspected in UI studios.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortraitIdentityState {
    KnownFace,
    MaskedFigure,
    UnknownSilhouette,
}

impl PortraitIdentityState {
    pub fn id_str(self) -> &'static str {
        match self {
            Self::KnownFace => "known",
            Self::MaskedFigure => "masked",
            Self::UnknownSilhouette => "silhouette",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::KnownFace => "Known Face",
            Self::MaskedFigure => "Masked Figure",
            Self::UnknownSilhouette => "Unknown Rumor (???)",
        }
    }
}

/// Built-in archetype presets selectable inside Stage 2 & the mid-run Vanity Mirror.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortraitArchetypePreset {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub parts: &'static [(&'static str, &'static str)],
    pub skin: u8,
    pub hair: u8,
    pub hair_sub: u8,
    pub eyes: u8,
    pub eyes_right: Option<u8>,
    pub cloth: u8,
    pub trim: u8,
    pub ornament: u8,
}

pub fn portrait_archetype_presets() -> Vec<PortraitArchetypePreset> {
    vec![
        PortraitArchetypePreset {
            id: "sword_disciple",
            label: "Frost Sword Disciple",
            description: "Crisp topknot, jade lapel robes, strapped jian & calm phoenix gaze.",
            parts: &[
                ("shoulder_prop", "prop_strapped_jian"),
                ("body", "body_hanfu_grace"),
                ("neck", "neck_jade_lapel"),
                ("robe_trim", "trim_sect_sash"),
                ("face", "face_oval_refined"),
                ("eyes", "eyes_phoenix_iris"),
                ("hair_crown", "crown_daoist_topknot"),
                ("hair_front", "hair_swept_bangs"),
                ("headwear", "head_jade_hairpin"),
                ("face_mask", "mask_none"),
                ("aura", "aura_spirit_mist"),
            ],
            skin: 0, hair: 0, hair_sub: 2, eyes: 2, eyes_right: None, cloth: 0, trim: 4, ornament: 2,
        },
        PortraitArchetypePreset {
            id: "beggar_rogue",
            label: "Gaibang Rogue",
            description: "Patched hemp, spirit gourd, bamboo staff & wry grin.",
            parts: &[
                ("shoulder_prop", "prop_spirit_gourd"),
                ("body", "body_patched_hemp"),
                ("neck", "neck_travel_scarf"),
                ("robe_trim", "trim_none"),
                ("face", "face_angular_hero"),
                ("scar", "scar_cheek_slash"),
                ("mouth", "mouth_smirk"),
                ("eyes", "eyes_warm_round"),
                ("hair_crown", "crown_high_ponytail"),
                ("hair_front", "hair_spiky_wanderer"),
                ("headwear", "head_martial_band"),
                ("face_mask", "mask_none"),
            ],
            skin: 2, hair: 1, hair_sub: 1, eyes: 0, eyes_right: None, cloth: 3, trim: 1, ornament: 3,
        },
        PortraitArchetypePreset {
            id: "stern_elder",
            label: "Sect Elder",
            description: "Silver beard, high mandarin collar, wisdom folds & golden halo.",
            parts: &[
                ("shoulder_prop", "prop_scroll_tube"),
                ("body", "body_broad_martial"),
                ("neck", "neck_high_collar"),
                ("robe_trim", "trim_gold_brocade"),
                ("face", "face_square_veteran"),
                ("age_lines", "age_elder_wisdom"),
                ("beard", "beard_sage_goatee"),
                ("brows", "brows_thick"),
                ("eyes", "eyes_half_lid"),
                ("hair_crown", "crown_daoist_topknot"),
                ("headwear", "head_none"),
                ("face_mask", "mask_none"),
                ("aura", "aura_jade_halo"),
            ],
            skin: 1, hair: 4, hair_sub: 4, eyes: 4, eyes_right: None, cloth: 6, trim: 0, ornament: 0,
        },
        PortraitArchetypePreset {
            id: "iron_assassin",
            label: "Masked Assassin",
            description: "Slate robes, crimson-iron demon mask, slit serpent eyes & douli hat.",
            parts: &[
                ("shoulder_prop", "prop_strapped_jian"),
                ("body", "body_broad_martial"),
                ("neck", "neck_travel_scarf"),
                ("robe_trim", "trim_iron_pauldron"),
                ("eyes", "eyes_slit_demon"),
                ("hair_back", "hair_back_wild"),
                ("headwear", "head_bamboo_douli"),
                ("face_mask", "mask_iron_demon"),
                ("aura", "aura_crimson_qi"),
            ],
            skin: 2, hair: 2, hair_sub: 7, eyes: 3, eyes_right: Some(4), cloth: 4, trim: 1, ornament: 1,
        },
        PortraitArchetypePreset {
            id: "monastic_monk",
            label: "Golden Bell Monk",
            description: "Saffron kasaya, prayer beads, calm brows & golden Buddha glow.",
            parts: &[
                ("shoulder_prop", "prop_bamboo_staff"),
                ("body", "body_monk_kasaya"),
                ("neck", "neck_prayer_beads"),
                ("robe_trim", "trim_none"),
                ("face", "face_round_youth"),
                ("brows", "brows_gentle"),
                ("mouth", "mouth_calm"),
                ("hair_back", "hair_back_short"),
                ("hair_crown", "crown_none"),
                ("headwear", "head_none"),
                ("face_mask", "mask_none"),
                ("aura", "aura_gold_immortal"),
            ],
            skin: 2, hair: 0, hair_sub: 0, eyes: 0, eyes_right: None, cloth: 7, trim: 0, ornament: 3,
        },
        PortraitArchetypePreset {
            id: "scholar_musician",
            label: "Guqin Scholar",
            description: "Carried seven-string zither, jade lapel, silk sash & refined gaze.",
            parts: &[
                ("shoulder_prop", "prop_guqin_neck"),
                ("body", "body_hanfu_grace"),
                ("neck", "neck_jade_lapel"),
                ("robe_trim", "trim_sect_sash"),
                ("face", "face_oval_refined"),
                ("mark", "mark_lotus_vermilion"),
                ("mouth", "mouth_calm"),
                ("hair_back", "hair_back_waist"),
                ("hair_crown", "crown_braided_loop"),
                ("hair_front", "hair_framing_strands"),
                ("headwear", "head_jade_hairpin"),
                ("face_mask", "mask_none"),
            ],
            skin: 0, hair: 2, hair_sub: 2, eyes: 5, eyes_right: None, cloth: 2, trim: 2, ornament: 2,
        },
        PortraitArchetypePreset {
            id: "northern_brawler",
            label: "Iron-Bone Brawler",
            description: "Snow-fur mantle, cross-blade scar, stubble & fierce grin.",
            parts: &[
                ("shoulder_prop", "prop_none"),
                ("body", "body_brigandine"),
                ("neck", "neck_high_collar"),
                ("robe_trim", "trim_fur_mantle"),
                ("face", "face_square_veteran"),
                ("scar", "scar_cross_blade"),
                ("beard", "beard_stubble"),
                ("mouth", "mouth_grin"),
                ("brows", "brows_thick"),
                ("hair_back", "hair_back_wild"),
                ("headwear", "head_martial_band"),
                ("face_mask", "mask_none"),
            ],
            skin: 2, hair: 3, hair_sub: 4, eyes: 4, eyes_right: None, cloth: 1, trim: 6, ornament: 1,
        },
        PortraitArchetypePreset {
            id: "veiled_mystery",
            label: "Veiled Immortal",
            description: "Porcelain fox or silk veil, amethyst robes, twin buns & star orbit.",
            parts: &[
                ("shoulder_prop", "prop_scroll_tube"),
                ("body", "body_hanfu_grace"),
                ("neck", "neck_jade_lapel"),
                ("robe_trim", "trim_gold_brocade"),
                ("face", "face_oval_refined"),
                ("eyes", "eyes_phoenix_iris"),
                ("lashes", "lashes_winged"),
                ("hair_back", "hair_back_waist"),
                ("hair_crown", "crown_twin_buns"),
                ("hair_front", "hair_framing_strands"),
                ("headwear", "head_lotus_crown"),
                ("face_mask", "mask_silk_veil"),
                ("aura", "aura_star_orbit"),
            ],
            skin: 0, hair: 8, hair_sub: 7, eyes: 2, eyes_right: Some(5), cloth: 5, trim: 7, ornament: 4,
        },
    ]
}

/// Encode a `PortraitOverride` into a compact, copy-pasteable `"XLP5:..."` Share Code.
pub fn encode_portrait_share_code(ovr: &PortraitOverride) -> String {
    let raw = serde_json::to_vec(ovr).unwrap_or_default();
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(5 + raw.len() * 2);
    s.push_str("XLP5:");
    for b in raw {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

/// Decode an `"XLP5:..."` Share Code back into a validated [`PortraitOverride`].
pub fn decode_portrait_share_code(code: &str) -> Result<PortraitOverride, String> {
    let hex = code
        .trim()
        .strip_prefix("XLP5:")
        .ok_or_else(|| "Share code must start with 'XLP5:'.".to_string())?;
    if hex.is_empty() || !hex.len().is_multiple_of(2) {
        return Err("Share code payload is incomplete or corrupted.".to_string());
    }
    let bytes = hex.as_bytes();
    let mut out = Vec::with_capacity(hex.len() / 2);
    for i in (0..bytes.len()).step_by(2) {
        let hi = hex_nibble(bytes[i]).ok_or("Invalid character in share code.")?;
        let lo = hex_nibble(bytes[i + 1]).ok_or("Invalid character in share code.")?;
        out.push((hi << 4) | lo);
    }
    serde_json::from_slice(&out).map_err(|e| format!("Invalid portrait share code: {e}"))
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(10 + (b - b'a')),
        b'A'..=b'F' => Some(10 + (b - b'A')),
        _ => None,
    }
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

/// Pick a part for every generated slot and colors from all 8 ramp channels.
pub fn generate(reg: &ContentRegistry, persona: Persona, rng: &mut SimRng) -> Option<Portrait> {
    let style = reg.portrait_style.as_ref()?;
    let mut parts = Vec::with_capacity(PortraitSlot::GENERATED.len());
    for slot in PortraitSlot::GENERATED {
        let options: Vec<&PortraitPartDef> =
            reg.portrait_parts.values().filter(|p| p.slot == slot && suits(p, persona)).collect();
        if let Some(part) = rng.pick_weighted(&options, |p| p.weight) {
            parts.push(part.id.clone());
        }
    }
    let human_skins = style.human_skin_count.unwrap_or(style.skin_tones.len()).min(style.skin_tones.len()).max(1);
    let pick = |rng: &mut SimRng, n: usize| rng.below(n.max(1) as u32) as u8;
    // Weight random hair rolls toward natural dark/warm jianghu tones (88%) while keeping
    // rare/silver/mystic ramps selectable in Character Creation, Presets & Vanity Mirror.
    let hair = if style.hair_colors.len() >= 4 && rng.chance(88) {
        pick(rng, 4)
    } else {
        pick(rng, style.hair_colors.len())
    };
    let hair_sub = if !style.hair_secondary_colors.is_empty() {
        Some(if rng.chance(85) {
            hair % style.hair_secondary_colors.len() as u8
        } else {
            let nat = style.hair_secondary_colors.len().min(4);
            pick(rng, nat)
        })
    } else {
        None
    };
    let eyes = pick(rng, style.eye_colors.len());
    let eyes_right = if style.eye_colors.len() > 1 && rng.chance(8) {
        let right = pick(rng, style.eye_colors.len());
        (right != eyes).then_some(right)
    } else {
        None
    };
    let cloth = if style.cloth_colors.len() >= 6 && rng.chance(88) {
        pick(rng, 6)
    } else {
        pick(rng, style.cloth_colors.len())
    };
    let trim = (!style.trim_colors.is_empty()).then(|| {
        let pool = if style.trim_colors.len() >= 5 && rng.chance(75) {
            5
        } else {
            style.trim_colors.len()
        };
        pick(rng, pool)
    });
    let ornament = (!style.ornament_colors.is_empty()).then(|| {
        let pool = if style.ornament_colors.len() >= 5 && rng.chance(75) {
            5
        } else {
            style.ornament_colors.len()
        };
        pick(rng, pool)
    });
    Some(Portrait {
        parts,
        skin: pick(rng, human_skins),
        hair,
        hair_sub,
        eyes,
        eyes_right,
        cloth,
        trim,
        ornament,
        transforms: BTreeMap::new(),
    })
}

fn ramp_at(ramp: &[u8], idx: usize) -> Option<u8> {
    ramp.get(idx).or_else(|| ramp.get(1)).or_else(|| ramp.first()).copied()
}

fn pick_ramp(list: &[Vec<u8>], i: u8) -> Option<&[u8]> {
    list.get(i as usize).or(list.first()).map(Vec::as_slice)
}

fn role_slot(style: &PortraitStyleDef, portrait: &Portrait, persona: Option<Persona>, c: char) -> Option<u8> {
    let elder = persona.is_some_and(|p| p.age >= style.elder_age);
    let hair = if elder {
        Some(style.elder_hair.as_slice())
    } else {
        pick_ramp(&style.hair_colors, portrait.hair)
    };
    let hair_sub = if elder {
        Some(style.elder_hair.as_slice())
    } else if !style.hair_secondary_colors.is_empty() {
        pick_ramp(&style.hair_secondary_colors, portrait.hair_sub.unwrap_or(portrait.hair))
    } else {
        hair
    };
    let skin = pick_ramp(&style.skin_tones, portrait.skin);
    let cloth = pick_ramp(&style.cloth_colors, portrait.cloth);
    let trim = if !style.trim_colors.is_empty() {
        pick_ramp(&style.trim_colors, portrait.trim.unwrap_or(0))
    } else {
        cloth
    };
    let orn = if !style.ornament_colors.is_empty() {
        pick_ramp(&style.ornament_colors, portrait.ornament.unwrap_or(0))
    } else {
        trim
    };
    match c {
        'K' => Some(style.outline),
        'W' => Some(style.eye_white),
        'M' => Some(style.lips),
        'E' => style.eye_colors.get(portrait.eyes as usize).or(style.eye_colors.first()).copied(),
        'e' => style
            .eye_colors
            .get(portrait.eyes_right.unwrap_or(portrait.eyes) as usize)
            .or(style.eye_colors.first())
            .copied(),
        'S' => ramp_at(skin?, 0),
        's' => ramp_at(skin?, 1),
        'H' => ramp_at(skin?, 2),
        'D' => ramp_at(skin?, 3),
        'R' => ramp_at(hair?, 0),
        'r' => ramp_at(hair?, 1),
        'h' => ramp_at(hair?, 2),
        'U' => ramp_at(hair?, 3),
        'F' => ramp_at(hair_sub?, 0),
        'f' => ramp_at(hair_sub?, 1),
        'L' => ramp_at(hair_sub?, 2),
        'C' => ramp_at(cloth?, 0),
        'c' => ramp_at(cloth?, 1),
        'A' => ramp_at(cloth?, 2),
        'X' => ramp_at(cloth?, 3),
        'T' => ramp_at(trim?, 0),
        'v' => ramp_at(trim?, 1),
        'V' => ramp_at(trim?, 2),
        'O' => ramp_at(orn?, 0),
        'o' => ramp_at(orn?, 1),
        'G' => ramp_at(orn?, 2),
        _ => None,
    }
}

/// Compose a portrait, back to front, honoring per-layer `PortraitTransform` nudges/flips,
/// external PNG layers, and mutation overlays.
pub fn compose(reg: &ContentRegistry, portrait: &Portrait, persona: Option<Persona>, mutations: &[String]) -> Option<PortraitImage> {
    let style = reg.portrait_style.as_ref()?;
    let size = style.size;
    let size_i = size as i32;
    let mut pixels = vec![None; (size * size) as usize];
    let mut layers: Vec<&PortraitPartDef> = portrait.parts.iter().filter_map(|id| reg.portrait_parts.get(id)).collect();
    layers.extend(
        reg.portrait_parts
            .values()
            .filter(|p| p.slot == PortraitSlot::Overlay && p.mutation.as_ref().is_some_and(|m| mutations.contains(m))),
    );
    layers.sort_by_key(|p| p.slot);
    for part in layers {
        let tf = portrait.transforms.get(&part.slot).copied().unwrap_or_default();
        let ndx = tf.dx.clamp(-6, 6) as i32;
        let ndy = tf.dy.clamp(-6, 6) as i32;
        if let Some((pw, ph, ref ppx)) = part.png_pixels {
            for dy in 0..ph {
                for dx in 0..pw {
                    let Some(slot) = ppx[(dy * pw + dx) as usize] else { continue };
                    let mut x = part.x + dx as i32;
                    if tf.flip_x {
                        x = size_i - 1 - x;
                    }
                    x += ndx;
                    let y = part.y + dy as i32 + ndy;
                    if x >= 0 && y >= 0 && x < size_i && y < size_i {
                        pixels[(y as u32 * size + x as u32) as usize] = Some(slot);
                    }
                }
            }
            continue;
        }
        for (dy, row) in part.rows().iter().enumerate() {
            for (dx, mut c) in row.chars().enumerate() {
                if c == '.' {
                    continue;
                }
                let mut x = part.x + dx as i32;
                if tf.flip_x {
                    x = size_i - 1 - x;
                    if part.slot == PortraitSlot::Eyes {
                        c = match c {
                            'E' => 'e',
                            'e' => 'E',
                            other => other,
                        };
                    }
                }
                x += ndx;
                let y = part.y + dy as i32 + ndy;
                if x < 0 || y < 0 || x >= size_i || y >= size_i {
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

/// Find palette indices suited for the dark ink-wash silhouette (`interior`, `rim`, `glow_eye`).
fn silhouette_palette_slots(style: &PortraitStyleDef) -> (u8, u8, u8) {
    let mut dark = style.outline;
    let mut dark_lum = u32::MAX;
    let mut rim = 0u8;
    let mut rim_dist = i32::MAX;
    let mut eye = style.eye_white;
    let mut eye_score = -1i32;
    for (i, c) in style.palette.iter().enumerate() {
        let lum = (c.r as u32 * 3 + c.g as u32 * 6 + c.b as u32) / 10;
        if lum < dark_lum {
            dark_lum = lum;
            dark = i as u8;
        }
        let d = (lum as i32 - 82).abs();
        let cool_bias = (c.b as i32 - c.r as i32).max(0) / 3;
        if d - cool_bias < rim_dist {
            rim_dist = d - cool_bias;
            rim = i as u8;
        }
        let cyan_score = (c.g as i32 + c.b as i32) - (c.r as i32 * 2);
        if c.g >= 140 && c.b >= 150 && cyan_score > eye_score {
            eye_score = cyan_score;
            eye = i as u8;
        }
    }
    (dark, rim, eye)
}

/// Convert any composed portrait into a crisp 2-tone ink-wash `???` silhouette with glowing eye slits.
pub fn to_unknown_silhouette(reg: &ContentRegistry, img: &PortraitImage) -> PortraitImage {
    let Some(style) = reg.portrait_style.as_ref() else {
        return img.clone();
    };
    let (dark, rim, eye) = silhouette_palette_slots(style);
    let sz = img.size as usize;
    let mut out = vec![None; img.pixels.len()];
    for y in 0..sz {
        for x in 0..sz {
            if img.pixels[y * sz + x].is_none() {
                continue;
            }
            let edge = (x == 0 || img.pixels[y * sz + x - 1].is_none())
                || (x + 1 == sz || img.pixels[y * sz + x + 1].is_none())
                || (y == 0 || img.pixels[(y - 1) * sz + x].is_none())
                || (y + 1 == sz || img.pixels[(y + 1) * sz + x].is_none());
            out[y * sz + x] = Some(if edge { rim } else { dark });
        }
    }
    // Glowing cyan narrow eye slits proportional to canvas size (96x96 -> y=36, x=35..41 & 54..60).
    let ey = (sz * 36) / 96;
    for (x0, x1) in [((sz * 35) / 96, (sz * 42) / 96), ((sz * 54) / 96, (sz * 61) / 96)] {
        for x in x0..x1.min(sz) {
            if ey < sz {
                out[ey * sz + x] = Some(eye);
            }
            if ey + 1 < sz && x > x0 && x + 1 < x1 {
                out[(ey + 1) * sz + x] = Some(style.eye_white);
            }
        }
    }
    PortraitImage { size: img.size, pixels: out }
}

fn replace_slot_part(reg: &ContentRegistry, parts: &mut Vec<String>, slot: PortraitSlot, new_id: &str) {
    if !reg.portrait_parts.contains_key(new_id) {
        return;
    }
    if let Some(pos) = parts
        .iter()
        .position(|pid| reg.portrait_parts.get(pid).is_some_and(|d| d.slot == slot))
    {
        parts[pos] = new_id.to_string();
    } else {
        parts.push(new_id.to_string());
    }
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

    /// 3-State Identity Portrait classification for viewing `target` from the protagonist's eyes.
    pub fn portrait_identity_state(&self, target: Entity) -> PortraitIdentityState {
        let world = self.world();
        if world.get::<DirectPlayerControl>(target).is_some() {
            return PortraitIdentityState::KnownFace;
        }
        let player = world.iter_entities().find_map(|er| {
            er.get::<DirectPlayerControl>().is_some().then_some(er.id())
        });
        let player_sid = player.and_then(|p| world.get::<StableId>(p).map(|s| s.0));
        if let Some(psid) = player_sid
            && world.get::<Companion>(target).is_some_and(|c| c.leader == psid)
        {
            return PortraitIdentityState::KnownFace;
        }
        let known = effective_knowledge(world, player, target);
        let ppos_opt = player.and_then(|p| world.get::<GridPos>(p).copied());
        let in_vision = world.get::<GridPos>(target).is_some_and(|gp| {
            world
                .get_resource::<crate::systems::PlayerVision>()
                .is_some_and(|v| v.visible.contains(*gp))
                || ppos_opt.is_some_and(|pp| pp.chebyshev(*gp) <= 2)
        });
        let has_rel = player_sid.zip(world.get::<StableId>(target).map(|s| s.0)).is_some_and(|(a, b)| {
            world
                .get_resource::<SocialGraph>()
                .is_some_and(|g| g.relations.get(&a).is_some_and(|m| m.contains_key(&b)))
        });
        if !in_vision && known == 0 && !has_rel {
            return PortraitIdentityState::UnknownSilhouette;
        }
        let kind = world.get::<CreatureKind>(target).map_or("", |k| k.0.as_str());
        let has_portrait_mask = world.get::<Portrait>(target).is_some_and(|p| {
            p.parts.iter().any(|pid| {
                pid != "mask_none"
                    && self
                        .content()
                        .portrait_parts
                        .get(pid)
                        .is_some_and(|d| d.slot == PortraitSlot::FaceMask)
            })
        });
        let veiled = is_face_veiled(world, target)
            || matches!(kind, "masked_cutthroat" | "masked_elder_assassin" | "jianghu_impostor")
            || has_portrait_mask;
        if veiled && (known & KNOW_INNER_HEART) == 0 {
            return PortraitIdentityState::MaskedFigure;
        }
        PortraitIdentityState::KnownFace
    }

    /// Render `target`'s portrait applying Phase 5's 3-State Identity Engine
    /// (`KnownFace`, `MaskedFigure`, or `UnknownSilhouette`).
    pub fn portrait_image_viewed(&self, target: Entity) -> Option<(PortraitIdentityState, PortraitImage)> {
        let world = self.world();
        let mut portrait = world.get::<Portrait>(target)?.clone();
        let persona = world.get::<Persona>(target).copied();
        let mutations = world.get::<Mutations>(target).map(|m| m.0.clone()).unwrap_or_default();
        let state = self.portrait_identity_state(target);
        match state {
            PortraitIdentityState::KnownFace => {
                // If an unmasked covert NPC has an auto mask_iron_demon/silk_veil, strip it once pierced.
                let player = world.iter_entities().find_map(|er| {
                    er.get::<DirectPlayerControl>().is_some().then_some(er.id())
                });
                let pierced = world.get::<DirectPlayerControl>(target).is_some()
                    || (effective_knowledge(world, player, target) & KNOW_INNER_HEART) != 0;
                if pierced && world.get::<DirectPlayerControl>(target).is_none() {
                    replace_slot_part(self.content(), &mut portrait.parts, PortraitSlot::FaceMask, "mask_none");
                }
                compose(self.content(), &portrait, persona, &mutations).map(|img| (state, img))
            }
            PortraitIdentityState::MaskedFigure => {
                let already_masked = portrait.parts.iter().any(|pid| {
                    pid != "mask_none"
                        && self
                            .content()
                            .portrait_parts
                            .get(pid)
                            .is_some_and(|d| d.slot == PortraitSlot::FaceMask)
                });
                if !already_masked {
                    let kind = world.get::<CreatureKind>(target).map_or("", |k| k.0.as_str());
                    let m_id = if kind == "jianghu_impostor" {
                        "mask_porcelain_fox"
                    } else if self.content().portrait_parts.contains_key("mask_iron_demon") {
                        "mask_iron_demon"
                    } else {
                        "mask_silk_veil"
                    };
                    replace_slot_part(self.content(), &mut portrait.parts, PortraitSlot::FaceMask, m_id);
                }
                compose(self.content(), &portrait, persona, &mutations).map(|img| (state, img))
            }
            PortraitIdentityState::UnknownSilhouette => {
                let base = compose(self.content(), &portrait, persona, &mutations)?;
                Some((state, to_unknown_silhouette(self.content(), &base)))
            }
        }
    }

    /// True when the player stands near a `bronze_vanity_mirror` (or inside the Dev Playtest Arena).
    pub fn can_use_vanity_mirror(&self) -> bool {
        if self.in_dev_arena() {
            return true;
        }
        let Some(ppos) = self.world().iter_entities().find_map(|er| {
            (er.get::<DirectPlayerControl>().is_some()).then(|| er.get::<GridPos>().copied()).flatten()
        }) else {
            return false;
        };
        self.world().iter_entities().any(|er| {
            er.get::<crate::components::PlacedFurniture>()
                .is_some_and(|pf| pf.def_id == "bronze_vanity_mirror")
                && er.get::<GridPos>().is_some_and(|gp| gp.chebyshev(ppos) <= 2)
        })
    }

    /// Restyle the living protagonist's `96x96` portrait mid-run (Bronze Vanity Mirror).
    pub fn restyle_player_portrait(&mut self, ovr: PortraitOverride) -> Result<String, String> {
        self.restyle_player_portrait_inner(ovr, true)
    }

    pub(crate) fn restyle_player_portrait_inner(&mut self, ovr: PortraitOverride, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let persona = self.world().get::<Persona>(player).copied().unwrap_or(Persona { sex: Sex::Male, age: 19 });
        let mut portrait = self
            .world()
            .get::<Portrait>(player)
            .cloned()
            .ok_or("Your vessel has no portrait to restyle.")?;
        apply_portrait_override(self.content(), &mut portrait, &ovr);
        let _ = persona;
        if let Some(mut p) = self.world_mut().get_mut::<Portrait>(player) {
            *p = portrait;
        }
        if record {
            self.push_replay(ReplayCommand::RestylePlayerPortrait(ovr));
        }
        let msg = "Adjusted your reflection in the Bronze Cloud-Dragon Vanity Mirror.".to_string();
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Targeted equip into a specific external `Body.parts[part_idx]` slot (Tab 2 Paper-Doll Swap!).
    pub fn equip_into_body_slot(&mut self, part_idx: usize, item_sid: u64) -> Result<String, String> {
        self.equip_into_body_slot_inner(part_idx, item_sid, true)
    }

    pub(crate) fn equip_into_body_slot_inner(&mut self, part_idx: usize, item_sid: u64, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let item = self
            .world()
            .iter_entities()
            .find_map(|er| (er.get::<StableId>().is_some_and(|s| s.0 == item_sid)).then_some(er.id()))
            .ok_or("Selected gear item was not found.")?;
        let owns = self
            .world()
            .get::<Inventory>(player)
            .is_some_and(|inv| inv.items.contains(&item));
        if !owns {
            return Err("Item is not in your pack or storage rings.".to_string());
        }
        let def = item_def(self.world(), item).ok_or("Cannot equip that item.")?.clone();
        let req_kind = def.equip.as_deref().ok_or("That item cannot be equipped.")?;
        let (part_name, prev_eq) = {
            let body = self.world().get::<Body>(player).ok_or("No body slots available.")?;
            let part = body.parts.get(part_idx).ok_or("Invalid equipment slot.")?;
            if part.internal {
                return Err("Cannot equip gear onto an internal meridian.".to_string());
            }
            if part.condition == crate::components::PartCondition::Severed {
                return Err(format!("Your {} is severed!", part.name));
            }
            if part.kind != req_kind {
                return Err(format!("{} fits a {req_kind} slot, not {}.", def.name, part.name));
            }
            if req_kind == "hand" && def.hands_required >= 2 && body.usable_hand_count() < def.hands_required as usize {
                return Err(format!("You need {} healthy hands to wield {}.", def.hands_required, def.name));
            }
            (part.name.clone(), part.equipped)
        };
        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
            inv.items.retain(|&e| e != item);
            if let Some(old) = prev_eq {
                inv.items.push(old);
            }
        }
        if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(item) {
            inst.container_sid = None;
        }
        if let Some(mut body) = self.world_mut().get_mut::<Body>(player)
            && let Some(part) = body.parts.get_mut(part_idx)
        {
            part.equipped = Some(item);
        }
        if record {
            self.push_replay(ReplayCommand::EquipIntoBodySlot {
                part_idx: part_idx as u16,
                item_sid,
            });
        }
        let dname = display_name(self.world(), item);
        let msg = if let Some(old) = prev_eq {
            let oname = display_name(self.world(), old);
            format!("Swapped {oname} → {dname} on your {part_name}.")
        } else {
            format!("Equipped {dname} on your {part_name}.")
        };
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Targeted unequip directly from `Body.parts[part_idx]` back into `Inventory`.
    pub fn unequip_body_slot(&mut self, part_idx: usize) -> Result<String, String> {
        self.unequip_body_slot_inner(part_idx, true)
    }

    pub(crate) fn unequip_body_slot_inner(&mut self, part_idx: usize, record: bool) -> Result<String, String> {
        let player = self.player().ok_or("No active protagonist.")?;
        let (part_name, old_item) = {
            let body = self.world().get::<Body>(player).ok_or("No body slots available.")?;
            let part = body.parts.get(part_idx).ok_or("Invalid equipment slot.")?;
            let old = part.equipped.ok_or("Nothing is equipped in that slot.")?;
            (part.name.clone(), old)
        };
        if let Some(mut body) = self.world_mut().get_mut::<Body>(player)
            && let Some(part) = body.parts.get_mut(part_idx)
        {
            part.equipped = None;
        }
        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
            inv.items.push(old_item);
        }
        if record {
            self.push_replay(ReplayCommand::UnequipBodySlot(part_idx as u16));
        }
        let dname = display_name(self.world(), old_item);
        let msg = format!("Unequipped {dname} from your {part_name}.");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}

/// Apply a [`PortraitOverride`] safely onto an existing [`Portrait`], resolving each part ID
/// by its true `PortraitSlot` so legacy 11/18-slot overrides migrate cleanly into 24 slots!
pub fn apply_portrait_override(reg: &ContentRegistry, portrait: &mut Portrait, o: &PortraitOverride) {
    let Some(style) = reg.portrait_style.as_ref() else { return };
    for (idx, part_id) in o.slot_parts.iter().enumerate() {
        if part_id.is_empty() {
            continue;
        }
        if let Some(def) = reg.portrait_parts.get(part_id) {
            replace_slot_part(reg, &mut portrait.parts, def.slot, part_id);
        } else if let Some(&slot) = PortraitSlot::GENERATED.get(idx) {
            replace_slot_part(reg, &mut portrait.parts, slot, part_id);
        }
    }
    if let Some(s) = o.skin {
        portrait.skin = s % style.skin_tones.len().max(1) as u8;
    }
    if let Some(h) = o.hair {
        portrait.hair = h % style.hair_colors.len().max(1) as u8;
    }
    if let Some(hs) = o.hair_sub
        && !style.hair_secondary_colors.is_empty()
    {
        portrait.hair_sub = Some(hs % style.hair_secondary_colors.len() as u8);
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
    if let Some(t) = o.trim
        && !style.trim_colors.is_empty()
    {
        portrait.trim = Some(t % style.trim_colors.len() as u8);
    }
    if let Some(orn) = o.ornament
        && !style.ornament_colors.is_empty()
    {
        portrait.ornament = Some(orn % style.ornament_colors.len() as u8);
    }
    for (&slot, &tf) in &o.transforms {
        let clamped = PortraitTransform {
            dx: tf.dx.clamp(-6, 6),
            dy: tf.dy.clamp(-6, 6),
            flip_x: tf.flip_x,
        };
        if clamped.is_identity() {
            portrait.transforms.remove(&slot);
        } else {
            portrait.transforms.insert(slot, clamped);
        }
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

/// Build a deterministic 24-layer portrait with optional species styling and explicit creator overrides.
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

    match species {
        PlayableSpecies::Human => {}
        PlayableSpecies::SpiritBeast => {
            replace_slot_part(reg, &mut portrait.parts, PortraitSlot::Headwear, "head_fox_ears");
        }
        PlayableSpecies::SwordSpirit => {
            if style.skin_tones.len() >= 7 {
                portrait.skin = 6;
            }
            replace_slot_part(reg, &mut portrait.parts, PortraitSlot::Mark, "mark_sword_sigil");
        }
        PlayableSpecies::YinGhost => {
            if style.skin_tones.len() >= 4 {
                portrait.skin = 3;
            }
            replace_slot_part(reg, &mut portrait.parts, PortraitSlot::Mark, "mark_jiangshi_talisman");
        }
        PlayableSpecies::PlantSpirit => {
            if style.skin_tones.len() >= 5 {
                portrait.skin = 4;
            }
            replace_slot_part(reg, &mut portrait.parts, PortraitSlot::Headwear, "head_lotus_crown");
        }
        PlayableSpecies::BronzeAutomaton => {
            if style.skin_tones.len() >= 6 {
                portrait.skin = 5;
            }
            replace_slot_part(reg, &mut portrait.parts, PortraitSlot::Headwear, "head_bronze_visor");
        }
        PlayableSpecies::HeartDemon => {
            if style.skin_tones.len() >= 5 {
                portrait.skin = 4;
            }
            replace_slot_part(reg, &mut portrait.parts, PortraitSlot::Mark, "mark_scar");
        }
    }

    if let Some(o) = ovr {
        apply_portrait_override(reg, &mut portrait, o);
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

/// Preview a 24-layer custom/non-human portrait (`(size, rgba)`).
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
