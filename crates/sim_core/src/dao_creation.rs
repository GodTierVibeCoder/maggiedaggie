//! Player-created Martial Arts & Cultivation Scriptures (`CustomArtsRegistry`),
//! 5-Layer Modular Dao Forge (Delivery + Payloads + Dao Vows/Tuning + Scriptures + VFX),
//! revision of low-comprehension flaws in seclusion, and transcription onto Jade-Slip manuals.

use crate::components::*;
use crate::content::{CultivationMethodDef, Element, IntRange, TechniqueDef, TechniqueEffect};
use crate::grid::GridPos;
use crate::nemesis::{NemesisBoard, NemesisMark};
use crate::rng::{SimRng, WorldSeed, streams};
use crate::skills::{SkillId, skill_level};
use crate::systems::{capitalize, label, push_log, push_log_seen};
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CustomArtKind {
    #[default]
    MartialStrike,
    QiBolt,
    FootworkLeap,
    GuardHeal,
    CultivationMethod,
}

impl CustomArtKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::MartialStrike => "Martial Strike",
            Self::QiBolt => "Qi Projection",
            Self::FootworkLeap => "Footwork Art",
            Self::GuardHeal => "Breathing Recovery",
            Self::CultivationMethod => "Cultivation Scripture",
        }
    }
}

/// Layer 1: Exact grid geometry delivery shape for custom martial techniques.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtDelivery {
    #[default]
    SingleStrike,
    CleaveArc,
    PiercingLine,
    NovaRing,
    TargetedBlast,
    DashThrough,
    ChainArc,
    SelfPulse,
}

impl ArtDelivery {
    pub const ALL: [Self; 8] = [
        Self::SingleStrike,
        Self::CleaveArc,
        Self::PiercingLine,
        Self::NovaRing,
        Self::TargetedBlast,
        Self::DashThrough,
        Self::ChainArc,
        Self::SelfPulse,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::SingleStrike => "single_strike",
            Self::CleaveArc => "cleave_arc",
            Self::PiercingLine => "piercing_line",
            Self::NovaRing => "nova_ring",
            Self::TargetedBlast => "targeted_blast",
            Self::DashThrough => "dash_through",
            Self::ChainArc => "chain_arc",
            Self::SelfPulse => "self_pulse",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SingleStrike => "Single Thrust",
            Self::CleaveArc => "3-Tile Cleave",
            Self::PiercingLine => "Piercing Wave",
            Self::NovaRing => "Nova Ring",
            Self::TargetedBlast => "Targeted Blast",
            Self::DashThrough => "Dash-Through",
            Self::ChainArc => "Chain Arc",
            Self::SelfPulse => "Self Pulse",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::SingleStrike => "Focused single-target blow (1.25x damage).",
            Self::CleaveArc => "Sweeps target cell plus both flanking tiles.",
            Self::PiercingLine => "Fires straight through every foe along the line.",
            Self::NovaRing => "Shockwave striking all surrounding enemies.",
            Self::TargetedBlast => "Detonates an elemental cross (3x3 at Heaven+).",
            Self::DashThrough => "Qinggong dash slicing every foe passed through.",
            Self::ChainArc => "Bounces up to 3 nearby foes (longer across water).",
            Self::SelfPulse => "Restorative inner-qi pulse that heals and cleanses.",
        }
    }

    pub fn budget_cost(self) -> u32 {
        match self {
            Self::SingleStrike => 15,
            Self::SelfPulse => 18,
            Self::CleaveArc => 24,
            Self::DashThrough => 28,
            Self::PiercingLine => 30,
            Self::NovaRing => 34,
            Self::TargetedBlast => 36,
            Self::ChainArc => 38,
        }
    }

    pub fn default_range(self) -> i32 {
        match self {
            Self::SingleStrike | Self::CleaveArc => 1,
            Self::NovaRing | Self::SelfPulse => 1,
            Self::DashThrough => 4,
            Self::PiercingLine => 5,
            Self::TargetedBlast | Self::ChainArc => 5,
        }
    }

    pub fn to_effect(self) -> TechniqueEffect {
        match self {
            Self::SingleStrike | Self::CleaveArc | Self::NovaRing => TechniqueEffect::Strike,
            Self::PiercingLine | Self::TargetedBlast | Self::ChainArc => TechniqueEffect::Bolt,
            Self::DashThrough => TechniqueEffect::Leap,
            Self::SelfPulse => TechniqueEffect::Heal,
        }
    }

    pub fn from_kind(kind: CustomArtKind) -> Self {
        match kind {
            CustomArtKind::MartialStrike => Self::SingleStrike,
            CustomArtKind::QiBolt => Self::PiercingLine,
            CustomArtKind::FootworkLeap => Self::DashThrough,
            CustomArtKind::GuardHeal => Self::SelfPulse,
            CustomArtKind::CultivationMethod => Self::SelfPulse,
        }
    }
}

/// Layer 2: Modular combat, terrain-physics, and rider payloads (up to 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtPayload {
    HeavyKnockback,
    PullGrapple,
    FlurryDouble,
    ArmorWeiyaPierce,
    MeridianTear,
    LifeSiphon,
    QiSiphon,
    StunImpact,
    RootBind,
    PaintSurface,
    KillRefund,
    BlinkBack,
    TerrainShatter,
    QiShieldGuard,
    VenomBurnDot,
}

impl ArtPayload {
    pub const ALL: [Self; 15] = [
        Self::HeavyKnockback,
        Self::PullGrapple,
        Self::FlurryDouble,
        Self::ArmorWeiyaPierce,
        Self::MeridianTear,
        Self::LifeSiphon,
        Self::QiSiphon,
        Self::StunImpact,
        Self::RootBind,
        Self::PaintSurface,
        Self::KillRefund,
        Self::BlinkBack,
        Self::TerrainShatter,
        Self::QiShieldGuard,
        Self::VenomBurnDot,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::HeavyKnockback => "heavy_knockback",
            Self::PullGrapple => "pull_grapple",
            Self::FlurryDouble => "flurry_double",
            Self::ArmorWeiyaPierce => "armor_weiya_pierce",
            Self::MeridianTear => "meridian_tear",
            Self::LifeSiphon => "life_siphon",
            Self::QiSiphon => "qi_siphon",
            Self::StunImpact => "stun_impact",
            Self::RootBind => "root_bind",
            Self::PaintSurface => "paint_surface",
            Self::KillRefund => "kill_refund",
            Self::BlinkBack => "blink_back",
            Self::TerrainShatter => "terrain_shatter",
            Self::QiShieldGuard => "qi_shield_guard",
            Self::VenomBurnDot => "venom_burn_dot",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::HeavyKnockback => "Heavy Knockback",
            Self::PullGrapple => "Pull Grapple",
            Self::FlurryDouble => "Double Flurry",
            Self::ArmorWeiyaPierce => "Armor Pierce",
            Self::MeridianTear => "Meridian Tear",
            Self::LifeSiphon => "Life Siphon",
            Self::QiSiphon => "Qi Siphon",
            Self::StunImpact => "Stun Blow",
            Self::RootBind => "Root Bind",
            Self::PaintSurface => "Surface Trail",
            Self::KillRefund => "Kill Refund",
            Self::BlinkBack => "Blink Return",
            Self::TerrainShatter => "Terrain Shatter",
            Self::QiShieldGuard => "Qi Guard Ward",
            Self::VenomBurnDot => "Elemental Sear",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::HeavyKnockback => "Hurls struck foes backward; wall collisions deal bonus smash damage.",
            Self::PullGrapple => "Yanks struck enemies 1 tile closer toward you.",
            Self::FlurryDouble => "Strikes twice per target at 62% power each, doubling rider triggers.",
            Self::ArmorWeiyaPierce => "Ignores half of armor and pierces enemy weiya suppression.",
            Self::MeridianTear => "35% chance to injure a random meridian on hit.",
            Self::LifeSiphon => "Drains 30% of damage dealt back as HP.",
            Self::QiSiphon => "Reclaims +3 Qi on every enemy struck.",
            Self::StunImpact => "Stuns struck foes for 1 full turn.",
            Self::RootBind => "Roots struck foes in place for 2 turns.",
            Self::PaintSurface => "Coats impacted tiles in an elemental surface for 5 turns.",
            Self::KillRefund => "If this cast slays an enemy, refunds 50% of Qi spent.",
            Self::BlinkBack => "Snaps you back to your origin tile after casting with an afterimage.",
            Self::TerrainShatter => "Smashes props for 60 dmg and shatters interior walls/rubble along impact.",
            Self::QiShieldGuard => "Wraps you in a Qi barrier (+5 HP ward & 1t Brace).",
            Self::VenomBurnDot => "Deals +4 armor-ignoring elemental sear and coats target tile.",
        }
    }

    pub fn self_pulse_summary(self) -> Option<&'static str> {
        match self {
            Self::HeavyKnockback => Some("Shockwave pushes adjacent foes away."),
            Self::PaintSurface => Some("Paints a 3x3 elemental aura around you."),
            Self::QiSiphon => Some("Restores +4 bonus Qi and purges 2 pill toxicity."),
            Self::LifeSiphon => Some("+35% bonus healing and attempts to mend a strained meridian."),
            Self::ArmorWeiyaPierce => Some("Vajra Ward: clears Rooted, calms -6 Heart Demon, +3 bonus HP."),
            Self::RootBind => Some("Earth Anchor: roots all enemies within 2 tiles for 2 turns."),
            Self::QiShieldGuard => Some("Reinforces Qi barrier (+8 HP ward, clears Stunned, 2t Brace)."),
            Self::VenomBurnDot => Some("Burns away toxins (-4 pill toxicity) and restores +4 HP."),
            Self::PullGrapple
            | Self::FlurryDouble
            | Self::MeridianTear
            | Self::StunImpact
            | Self::KillRefund
            | Self::BlinkBack
            | Self::TerrainShatter => None,
        }
    }

    pub fn works_with_delivery(self, delivery: ArtDelivery) -> bool {
        if delivery == ArtDelivery::SelfPulse {
            self.self_pulse_summary().is_some()
        } else {
            true
        }
    }

    pub fn budget_cost(self) -> u32 {
        match self {
            Self::HeavyKnockback => 18,
            Self::PullGrapple => 16,
            Self::FlurryDouble => 26,
            Self::ArmorWeiyaPierce => 24,
            Self::MeridianTear => 22,
            Self::LifeSiphon => 22,
            Self::QiSiphon => 20,
            Self::StunImpact => 24,
            Self::RootBind => 18,
            Self::PaintSurface => 16,
            Self::KillRefund => 20,
            Self::BlinkBack => 22,
            Self::TerrainShatter => 20,
            Self::QiShieldGuard => 20,
            Self::VenomBurnDot => 18,
        }
    }
}

/// Layer 3: Intentional Xianxia vows/restrictions that expand Comprehension Budget (up to 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtVow {
    WeaponLockedJian,
    WeaponLockedDao,
    BarehandOnly,
    BloodSacrifice,
    DesperateDao,
    WindupStance,
    StanceFierceOnly,
    StanceStillOnly,
    NightMoonVow,
    UnleashedAuraVow,
    HeavyCooldown,
}

impl ArtVow {
    pub const ALL: [Self; 11] = [
        Self::WeaponLockedJian,
        Self::WeaponLockedDao,
        Self::BarehandOnly,
        Self::BloodSacrifice,
        Self::DesperateDao,
        Self::WindupStance,
        Self::StanceFierceOnly,
        Self::StanceStillOnly,
        Self::NightMoonVow,
        Self::UnleashedAuraVow,
        Self::HeavyCooldown,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::WeaponLockedJian => "weapon_locked_jian",
            Self::WeaponLockedDao => "weapon_locked_dao",
            Self::BarehandOnly => "barehand_only",
            Self::BloodSacrifice => "blood_sacrifice",
            Self::DesperateDao => "desperate_dao",
            Self::WindupStance => "windup_stance",
            Self::StanceFierceOnly => "stance_fierce_only",
            Self::StanceStillOnly => "stance_still_only",
            Self::NightMoonVow => "night_moon_vow",
            Self::UnleashedAuraVow => "unleashed_aura_vow",
            Self::HeavyCooldown => "heavy_cooldown",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::WeaponLockedJian => "Jian-Only Vow",
            Self::WeaponLockedDao => "Dao-Only Vow",
            Self::BarehandOnly => "Barehand (0 Qi)",
            Self::BloodSacrifice => "Blood Cost (15% HP)",
            Self::DesperateDao => "Desperate (<=50% HP)",
            Self::WindupStance => "Rooted Stance (1t)",
            Self::StanceFierceOnly => "Fierce Stance",
            Self::StanceStillOnly => "Still Stance (+15%)",
            Self::NightMoonVow => "Night/Dusk Vow",
            Self::UnleashedAuraVow => "Unleashed Aura",
            Self::HeavyCooldown => "4t Recovery",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::WeaponLockedJian => "Requires wielding a jian sword (+22 budget). Conflicts with Dao-Only and Barehand.",
            Self::WeaponLockedDao => "Requires wielding a dao saber (+22 budget). Conflicts with Jian-Only and Barehand.",
            Self::BarehandOnly => "Requires empty hands and lowers base cast cost to 0 Qi (+24 budget). Conflicts with weapon vows.",
            Self::BloodSacrifice => "Pays 15% max HP on every cast (+28 budget). Cannot cast at or below 15% HP.",
            Self::DesperateDao => "Only usable at 50% HP or below; grants +25% damage (+30 budget).",
            Self::WindupStance => "Roots you in place for 1 turn after casting (+20 budget).",
            Self::StanceFierceOnly => "Requires Fierce (Gang) martial stance (+20 budget). Conflicts with Still Stance.",
            Self::StanceStillOnly => "Requires Still (Jing) stance and adds +15% damage (+22 budget). Conflicts with Fierce.",
            Self::NightMoonVow => "Only usable during Dusk/Night or underground (+24 budget).",
            Self::UnleashedAuraVow => "Requires Unleashed aura stance (+18 budget).",
            Self::HeavyCooldown => "Imposes a 4-turn recovery cooldown after each cast (+24 budget).",
        }
    }

    pub fn conflicts_with(self, other: Self) -> bool {
        matches!(
            (self, other),
            (Self::WeaponLockedJian, Self::WeaponLockedDao | Self::BarehandOnly)
                | (Self::WeaponLockedDao, Self::WeaponLockedJian | Self::BarehandOnly)
                | (Self::BarehandOnly, Self::WeaponLockedJian | Self::WeaponLockedDao)
                | (Self::StanceFierceOnly, Self::StanceStillOnly)
                | (Self::StanceStillOnly, Self::StanceFierceOnly)
        )
    }

    pub fn conflicting_ids(self) -> &'static [&'static str] {
        match self {
            Self::WeaponLockedJian => &["weapon_locked_dao", "barehand_only"],
            Self::WeaponLockedDao => &["weapon_locked_jian", "barehand_only"],
            Self::BarehandOnly => &["weapon_locked_jian", "weapon_locked_dao"],
            Self::StanceFierceOnly => &["stance_still_only"],
            Self::StanceStillOnly => &["stance_fierce_only"],
            Self::BloodSacrifice
            | Self::DesperateDao
            | Self::WindupStance
            | Self::NightMoonVow
            | Self::UnleashedAuraVow
            | Self::HeavyCooldown => &[],
        }
    }

    pub fn validate_vows(vows: &[Self]) -> Result<(), String> {
        for (i, &a) in vows.iter().enumerate() {
            for &b in &vows[i + 1..] {
                if a.conflicts_with(b) {
                    return Err(format!(
                        "Conflicting Dao vows: [{}] cannot be combined with [{}].",
                        a.label(),
                        b.label()
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn budget_bonus(self) -> u32 {
        match self {
            Self::WeaponLockedJian | Self::WeaponLockedDao => 22,
            Self::BarehandOnly => 24,
            Self::BloodSacrifice => 28,
            Self::DesperateDao => 30,
            Self::WindupStance | Self::StanceFierceOnly => 20,
            Self::StanceStillOnly => 22,
            Self::NightMoonVow | Self::HeavyCooldown => 24,
            Self::UnleashedAuraVow => 18,
        }
    }
}

/// Layer 3+ Bonus: Resonant Dao Synergies rewarding thematic Dao/Delivery/Payload/Vow pairings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DaoSynergy {
    ShadowlessFlash,
    ConductiveTempest,
    SanguineCycle,
    MountainBreaker,
    CrimsonLotusDetonation,
    VajraSanctum,
}

impl DaoSynergy {
    pub fn id(self) -> &'static str {
        match self {
            Self::ShadowlessFlash => "shadowless_flash",
            Self::ConductiveTempest => "conductive_tempest",
            Self::SanguineCycle => "sanguine_cycle",
            Self::MountainBreaker => "mountain_breaker",
            Self::CrimsonLotusDetonation => "crimson_lotus_detonation",
            Self::VajraSanctum => "vajra_sanctum",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ShadowlessFlash => "Shadowless Flash-Step",
            Self::ConductiveTempest => "Conductive Tempest",
            Self::SanguineCycle => "Sanguine Cycle",
            Self::MountainBreaker => "Mountain-Breaking Palm",
            Self::CrimsonLotusDetonation => "Crimson Lotus Detonation",
            Self::VajraSanctum => "Vajra Sanctum",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::ShadowlessFlash => "+25% ambush dmg vs full-HP foes; kills refund +1 extra Qi & clear Rooted.",
            Self::ConductiveTempest => "Wets primary target before jump so lightning chains +1 extra foe.",
            Self::SanguineCycle => "Boosts life siphon to 45%; excess healing restores +2 Qi.",
            Self::MountainBreaker => "Increases knockback force to 18 and smashes adjacent cover.",
            Self::CrimsonLotusDetonation => "+15% AoE dmg and ignites all impacted tiles with extended Fire.",
            Self::VajraSanctum => "+25% heal and grants 2 turns of Iron Brace guard.",
        }
    }

    pub fn budget_discount(self) -> u32 {
        8
    }
}

pub fn detect_dao_synergy(
    dao: &str,
    element: Option<Element>,
    delivery: ArtDelivery,
    payloads: &[ArtPayload],
    vows: &[ArtVow],
) -> Option<DaoSynergy> {
    if dao == "sword" && delivery == ArtDelivery::DashThrough && payloads.contains(&ArtPayload::KillRefund) {
        return Some(DaoSynergy::ShadowlessFlash);
    }
    if dao == "thunder" && delivery == ArtDelivery::ChainArc && payloads.contains(&ArtPayload::PaintSurface) {
        return Some(DaoSynergy::ConductiveTempest);
    }
    if (dao == "blood" || vows.contains(&ArtVow::BloodSacrifice)) && payloads.contains(&ArtPayload::LifeSiphon) {
        return Some(DaoSynergy::SanguineCycle);
    }
    if (dao == "fist" || vows.contains(&ArtVow::BarehandOnly)) && payloads.contains(&ArtPayload::HeavyKnockback) {
        return Some(DaoSynergy::MountainBreaker);
    }
    if element == Some(Element::Fire)
        && matches!(delivery, ArtDelivery::NovaRing | ArtDelivery::TargetedBlast)
        && (vows.contains(&ArtVow::WindupStance) || payloads.contains(&ArtPayload::PaintSurface))
    {
        return Some(DaoSynergy::CrimsonLotusDetonation);
    }
    if delivery == ArtDelivery::SelfPulse
        && payloads.contains(&ArtPayload::ArmorWeiyaPierce)
        && (payloads.contains(&ArtPayload::HeavyKnockback) || payloads.contains(&ArtPayload::RootBind))
    {
        return Some(DaoSynergy::VajraSanctum);
    }
    None
}

pub fn detect_synergy_for_technique(t: &CustomTechniqueDef) -> Option<DaoSynergy> {
    detect_dao_synergy(
        t.dao.as_deref().unwrap_or(""),
        t.element,
        t.delivery,
        &t.payloads,
        &t.vows,
    )
}

/// Layer 4: Core passive law trait for custom Cultivation Scriptures.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScriptureLaw {
    #[default]
    Balanced,
    SwordHeart,
    BodyQiFusion,
    ShadowVeil,
    TribulationWard,
    AlchemyFlame,
}

impl ScriptureLaw {
    pub const ALL: [Self; 6] = [
        Self::Balanced,
        Self::SwordHeart,
        Self::BodyQiFusion,
        Self::ShadowVeil,
        Self::TribulationWard,
        Self::AlchemyFlame,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Balanced => "balanced",
            Self::SwordHeart => "sword_heart",
            Self::BodyQiFusion => "body_qi_fusion",
            Self::ShadowVeil => "shadow_veil",
            Self::TribulationWard => "tribulation_ward",
            Self::AlchemyFlame => "alchemy_flame",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Balanced => "Balanced Breath",
            Self::SwordHeart => "Sword-Heart",
            Self::BodyQiFusion => "Body-Qi Fusion",
            Self::ShadowVeil => "Shadow Veil",
            Self::TribulationWard => "Tribulation Ward",
            Self::AlchemyFlame => "Alchemy Flame",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::Balanced => "Steady qi circulation with zero instability.",
            Self::SwordHeart => "+10% sword damage and cleaner sword-qi intent.",
            Self::BodyQiFusion => "Slowly tempers flesh during every meditation.",
            Self::ShadowVeil => "Masks aura and lowers suspicion/probe exposure.",
            Self::TribulationWard => "-15% lightning tribulation wave damage.",
            Self::AlchemyFlame => "Calmer cauldron fire and lower backlash odds.",
        }
    }

    pub fn budget_cost(self) -> u32 {
        match self {
            Self::Balanced => 10,
            Self::SwordHeart | Self::BodyQiFusion | Self::ShadowVeil | Self::AlchemyFlame => 24,
            Self::TribulationWard => 28,
        }
    }
}

/// Layer 5: Visual FX motif played on cast in Godot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtVfxMotif {
    #[default]
    SwordCrescent,
    JaggedLightning,
    LotusBloom,
    FlameWave,
    FrostLance,
    BloodSlash,
    InkSeal,
    PhantomDash,
    VoidShockwave,
}

impl ArtVfxMotif {
    pub const ALL: [Self; 9] = [
        Self::SwordCrescent,
        Self::JaggedLightning,
        Self::LotusBloom,
        Self::FlameWave,
        Self::FrostLance,
        Self::BloodSlash,
        Self::InkSeal,
        Self::PhantomDash,
        Self::VoidShockwave,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::SwordCrescent => "sword_crescent",
            Self::JaggedLightning => "jagged_lightning",
            Self::LotusBloom => "lotus_bloom",
            Self::FlameWave => "flame_wave",
            Self::FrostLance => "frost_lance",
            Self::BloodSlash => "blood_slash",
            Self::InkSeal => "ink_seal",
            Self::PhantomDash => "phantom_dash",
            Self::VoidShockwave => "void_shockwave",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SwordCrescent => "Sword Crescent",
            Self::JaggedLightning => "Jagged Lightning",
            Self::LotusBloom => "Lotus Bloom",
            Self::FlameWave => "Flame Wave",
            Self::FrostLance => "Frost Lance",
            Self::BloodSlash => "Blood Slash",
            Self::InkSeal => "Ink Seal",
            Self::PhantomDash => "Phantom Dash",
            Self::VoidShockwave => "Void Shockwave",
        }
    }

    pub fn infer(delivery: ArtDelivery, dao: &str, element: Option<Element>) -> Self {
        if delivery == ArtDelivery::DashThrough {
            return Self::PhantomDash;
        }
        if delivery == ArtDelivery::SelfPulse {
            return Self::LotusBloom;
        }
        if delivery == ArtDelivery::ChainArc || dao == "thunder" {
            return Self::JaggedLightning;
        }
        if delivery == ArtDelivery::NovaRing {
            return Self::VoidShockwave;
        }
        if dao == "blood" {
            return Self::BloodSlash;
        }
        if dao == "seal" {
            return Self::InkSeal;
        }
        match element {
            Some(Element::Fire) => Self::FlameWave,
            Some(Element::Water) => Self::FrostLance,
            Some(Element::Wood) => Self::LotusBloom,
            _ => Self::SwordCrescent,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtFlaw {
    QiBacklashOnMiss,
    MeridianStrain,
    HeartDemonWhisper,
    ElementalVulnerability,
    LeakyQiCost,
}

impl ArtFlaw {
    pub fn label(self) -> &'static str {
        match self {
            Self::QiBacklashOnMiss => "Qi Backlash on Miss",
            Self::MeridianStrain => "Meridian Strain",
            Self::HeartDemonWhisper => "Heart-Demon Whisper",
            Self::ElementalVulnerability => "Elemental Bleed",
            Self::LeakyQiCost => "Leaky Qi Cost (+2 qi)",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomArtSpec {
    pub name: String,
    pub kind: CustomArtKind,
    pub dao: String,
    pub element: Option<Element>,
    /// Layer 1: Exact delivery shape (`None` infers from `kind` for legacy callers).
    pub delivery: Option<ArtDelivery>,
    /// Layer 2: Up to 3 distinct payloads.
    pub payloads: Vec<ArtPayload>,
    /// Layer 3: Up to 2 distinct Dao vows (+budget bonuses).
    pub vows: Vec<ArtVow>,
    /// Layer 3: Power tuning percent (`0` = default 100%, clamped `80..=160`).
    pub power_scale: u16,
    /// Layer 3: Bonus range (`0..=3`).
    pub bonus_range: u8,
    /// Layer 3: Extra Qi cost willingly paid for extra budget (`0..=8`).
    pub extra_qi_cost: u8,
    /// Layer 4: Up to 2 focused meridians for custom Cultivation Scriptures.
    pub meridian_focus: Vec<String>,
    /// Layer 4: Passive Dao law trait for custom Cultivation Scriptures.
    pub dao_law: ScriptureLaw,
    /// Layer 4: Taiwu-style reverse-circulated scripture (+35% speed, +Heart Demon).
    pub reverse_circulated: bool,
    /// Layer 4: Optional mastery milestone tag (`50%` / `100%`).
    pub evolution_milestone: String,
    /// Layer 5: Visual FX motif played in Godot.
    pub vfx_motif: Option<ArtVfxMotif>,
    /// Layer 5: Palette slot override (`0` = auto from element/dao).
    pub vfx_color: u8,
    /// Layer 5: Optional floating battle cry callout (max 24 chars).
    pub callout: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomArtForecast {
    pub score: u32,
    pub min_score: u32,
    pub budget_cap: u32,
    pub budget_used: u32,
    pub overflow: u32,
    pub overflow_blocked: bool,
    pub forge_qi_cost: i32,
    pub seclusion_days: u32,
    pub success_chance_pct: u8,
    pub grade: String,
    pub perfection: u8,
    pub flaw_count: usize,
    pub est_qi_cost: i32,
    pub est_range: i32,
    pub est_min_dmg: i32,
    pub est_max_dmg: i32,
    pub est_heal: i32,
    pub lore_budget_bonus: u32,
    pub manual_budget_bonus: u32,
    pub discount_saved: u32,
    pub vow_conflict: Option<String>,
    pub est_scripture_speed_pct: u32,
    pub est_scripture_qi_bonus: i32,
    pub est_scripture_bt_bonus: i32,
    pub est_scripture_max_realm: String,
    pub preview_cells: Vec<(i32, i32)>,
    pub preview_target: (i32, i32),
    pub synergy_id: Option<String>,
    pub synergy_label: Option<String>,
    pub synergy_summary: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgePreset {
    pub id: String,
    pub label: String,
    pub summary: String,
    pub kind: String,
    pub delivery: String,
    pub dao: String,
    pub element: String,
    pub payloads: Vec<String>,
    pub vows: Vec<String>,
    pub power_scale: u16,
    pub bonus_range: u8,
    pub extra_qi_cost: u8,
    pub meridian_focus: Vec<String>,
    pub dao_law: String,
    pub reverse_circulated: bool,
    pub vfx_motif: String,
    pub vfx_color: u8,
}

pub fn scripture_meridian_summary(id: &str) -> &'static str {
    match id {
        "ren_vessel" => "+2 Qi per meditation and +6% Max Qi capacity.",
        "du_vessel" => "+4% breakthrough bonus and +10% cultivation speed.",
        "heart" => "-25% Heart Demon gain, calms -1 demon/tick, +1 Qi, +2% breakthrough.",
        "lung" => "+2 Qi per meditation and +1 movement speed.",
        "kidney" => "+12% cultivation speed and +6% Max HP resilience.",
        "liver" => "Purges 1 pill toxicity per meditation tick and +1 Qi.",
        _ => "Balanced meridian circulation.",
    }
}

pub fn default_meridian_for_art(dao: &str, element: Option<Element>) -> Option<String> {
    if matches!(dao, "unarmed" | "body" | "flesh" | "barehand") {
        return None;
    }
    if matches!(dao, "sword" | "sabre") || element == Some(Element::Metal) {
        return Some("lung".to_string());
    }
    if dao == "blood" || element == Some(Element::Fire) {
        return Some("heart".to_string());
    }
    if dao == "thunder" || element == Some(Element::Water) {
        return Some("kidney".to_string());
    }
    if matches!(dao, "wood" | "poison" | "alchemy") || element == Some(Element::Wood) {
        return Some("liver".to_string());
    }
    if matches!(dao, "soul" | "void" | "seal") {
        return Some("du_vessel".to_string());
    }
    Some("ren_vessel".to_string())
}

fn scripture_meridian_bonuses(merid_focus: &[String]) -> (u32, i32, i32) {
    let mut spd = 0u32;
    let mut qi = 0i32;
    let mut bt = 0i32;
    for m in merid_focus.iter().take(2) {
        match m.as_str() {
            "ren_vessel" => qi += 2,
            "lung" => qi += 2,
            "liver" => qi += 1,
            "du_vessel" => {
                bt += 4;
                spd += 10;
            }
            "kidney" => spd += 12,
            "heart" => {
                qi += 1;
                bt += 2;
            }
            _ => {}
        }
    }
    (spd, qi, bt)
}

fn projected_scripture_stats(
    score: u32,
    grade: &str,
    reverse_circulated: bool,
    merid_focus: &[String],
) -> (u32, i32, i32, &'static str) {
    let (m_spd, m_qi, m_bt) = scripture_meridian_bonuses(merid_focus);
    let base_pct = 95 + (score / 4).min(135) + m_spd;
    let pct = if reverse_circulated { base_pct * 135 / 100 } else { base_pct };
    let qi_bonus = 2 + (score / 60) as i32 + m_qi;
    let bt_bonus = (score / 50) as i32 + m_bt;
    let max_realm = match grade {
        "immortal" => "immortal_monarch",
        "heaven" => "tribulation_transcendence",
        "earth" => "nascent_soul",
        "spirit" => "core_formation",
        _ => "foundation_establishment",
    };
    (pct, qi_bonus, bt_bonus, max_realm)
}

fn compute_preview_geometry(
    delivery: ArtDelivery,
    grade: &str,
    est_range: i32,
    payloads: &[ArtPayload],
) -> (Vec<(i32, i32)>, (i32, i32)) {
    let mut cells = Vec::new();
    let target = match delivery {
        ArtDelivery::SingleStrike => {
            cells.push((1, 0));
            (1, 0)
        }
        ArtDelivery::CleaveArc => {
            cells.extend([(1, 0), (1, -1), (1, 1)]);
            (1, 0)
        }
        ArtDelivery::PiercingLine | ArtDelivery::DashThrough => {
            let r = est_range.clamp(1, 3);
            for x in 1..=r {
                cells.push((x, 0));
            }
            (r, 0)
        }
        ArtDelivery::NovaRing => {
            let rad = if matches!(grade, "earth" | "heaven" | "immortal") { 2 } else { 1 };
            for dy in -rad..=rad {
                for dx in -rad..=rad {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    cells.push((dx, dy));
                }
            }
            (0, 0)
        }
        ArtDelivery::TargetedBlast => {
            let cx = est_range.clamp(1, 2);
            let full_sq = matches!(grade, "heaven" | "immortal");
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    if !full_sq && dx.abs() + dy.abs() > 1 {
                        continue;
                    }
                    cells.push((cx + dx, dy));
                }
            }
            (cx, 0)
        }
        ArtDelivery::ChainArc => {
            cells.extend([(2, 0), (3, -1), (2, 2), (3, 1)]);
            (2, 0)
        }
        ArtDelivery::SelfPulse => {
            if payloads.contains(&ArtPayload::RootBind) {
                for dy in -2i32..=2 {
                    for dx in -2i32..=2 {
                        cells.push((dx, dy));
                    }
                }
            } else if payloads.contains(&ArtPayload::PaintSurface)
                || payloads.contains(&ArtPayload::HeavyKnockback)
            {
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        cells.push((dx, dy));
                    }
                }
            } else {
                cells.push((0, 0));
            }
            (0, 0)
        }
    };
    (cells, target)
}

pub fn forge_presets() -> Vec<ForgePreset> {
    vec![
        ForgePreset {
            id: "flash_step_blade".into(),
            label: "Flash-Step Blade".into(),
            summary: "Dash-through jian slice with armor pierce and kill Qi refund.".into(),
            kind: "footwork_leap".into(),
            delivery: "dash_through".into(),
            dao: "sword".into(),
            element: "metal".into(),
            payloads: vec!["kill_refund".into(), "armor_weiya_pierce".into()],
            vows: vec!["weapon_locked_jian".into()],
            power_scale: 100,
            bonus_range: 0,
            extra_qi_cost: 0,
            meridian_focus: vec![],
            dao_law: "balanced".into(),
            reverse_circulated: false,
            vfx_motif: "phantom_dash".into(),
            vfx_color: 30,
        },
        ForgePreset {
            id: "conductive_storm".into(),
            label: "Storm Chain".into(),
            summary: "Water-slick lightning arc that paints wet tiles and stuns foes.".into(),
            kind: "qi_bolt".into(),
            delivery: "chain_arc".into(),
            dao: "thunder".into(),
            element: "water".into(),
            payloads: vec!["paint_surface".into(), "stun_impact".into()],
            vows: vec!["windup_stance".into()],
            power_scale: 100,
            bonus_range: 0,
            extra_qi_cost: 0,
            meridian_focus: vec![],
            dao_law: "balanced".into(),
            reverse_circulated: false,
            vfx_motif: "jagged_lightning".into(),
            vfx_color: 30,
        },
        ForgePreset {
            id: "blood_vow_breaker".into(),
            label: "Blood Breaker".into(),
            summary: "High-risk blood-vow saber flurry that siphons HP back.".into(),
            kind: "martial_strike".into(),
            delivery: "single_strike".into(),
            dao: "sabre".into(),
            element: "fire".into(),
            payloads: vec!["flurry_double".into(), "life_siphon".into()],
            vows: vec!["blood_sacrifice".into(), "weapon_locked_dao".into()],
            power_scale: 120,
            bonus_range: 0,
            extra_qi_cost: 0,
            meridian_focus: vec![],
            dao_law: "balanced".into(),
            reverse_circulated: false,
            vfx_motif: "blood_slash".into(),
            vfx_color: 26,
        },
        ForgePreset {
            id: "vajra_lotus_pulse".into(),
            label: "Vajra Pulse".into(),
            summary: "Barehand 0-Qi inner pulse with shockwave and Vajra Ward.".into(),
            kind: "guard_heal".into(),
            delivery: "self_pulse".into(),
            dao: "fist".into(),
            element: "earth".into(),
            payloads: vec!["heavy_knockback".into(), "armor_weiya_pierce".into()],
            vows: vec!["barehand_only".into()],
            power_scale: 100,
            bonus_range: 0,
            extra_qi_cost: 0,
            meridian_focus: vec![],
            dao_law: "balanced".into(),
            reverse_circulated: false,
            vfx_motif: "lotus_bloom".into(),
            vfx_color: 29,
        },
        ForgePreset {
            id: "sword_heart_sutra".into(),
            label: "Sword Sutra".into(),
            summary: "Core Formation+ Sword-Heart scripture focused on Du and Ren vessels.".into(),
            kind: "cultivation_method".into(),
            delivery: "self_pulse".into(),
            dao: "sword".into(),
            element: "metal".into(),
            payloads: vec![],
            vows: vec![],
            power_scale: 100,
            bonus_range: 0,
            extra_qi_cost: 0,
            meridian_focus: vec!["du_vessel".into(), "ren_vessel".into()],
            dao_law: "sword_heart".into(),
            reverse_circulated: false,
            vfx_motif: "sword_crescent".into(),
            vfx_color: 29,
        },
    ]
}

pub fn generate_xianxia_art_name(spec: &CustomArtSpec, variant: u32) -> (String, String) {
    let elem_words: &[&str] = match spec.element {
        Some(Element::Fire) => &["Crimson", "Blazing", "Cinder", "Solar", "Vermilion"],
        Some(Element::Water) => &["Azure", "Tidal", "Frost", "Moonlit", "Abyssal"],
        Some(Element::Wood) => &["Verdant", "Jade", "Lotus", "Briar", "Spring"],
        Some(Element::Earth) => &["Basalt", "Golden", "Mountain", "Amber", "Titan"],
        Some(Element::Metal) => &["Silver", "Sovereign", "Razor", "Gilded", "White"],
        None => &["Celestial", "Cloud", "Spirit", "Void", "Nine-Heavens"],
    };
    let dao_words: &[&str] = match spec.dao.as_str() {
        "sword" => &["Sword", "Jian", "Blade", "Edge"],
        "sabre" => &["Sabre", "Broadblade", "Cleaver", "Fang"],
        "fist" => &["Palm", "Fist", "Knuckle", "Vajra"],
        "thunder" => &["Thunder", "Lightning", "Tempest", "Bolt"],
        "blood" => &["Blood", "Sanguine", "Crimson-Vein", "Asura"],
        "soul" => &["Soul", "Spirit", "Wraith", "Mind"],
        "seal" => &["Seal", "Sigil", "Talisman", "Glyph"],
        "void" => &["Void", "Shadow", "Rift", "Phantom"],
        _ => &["Dao", "Origin", "Primal", "Heaven"],
    };
    let delivery = spec.delivery.unwrap_or_else(|| ArtDelivery::from_kind(spec.kind));
    let form_words: &[&str] = if spec.kind == CustomArtKind::CultivationMethod {
        match spec.dao_law {
            ScriptureLaw::SwordHeart => &["Sword Sutra", "Edge Canon", "Heart Classic"],
            ScriptureLaw::BodyQiFusion => &["Furnace Sutra", "Bone Canon", "Marrow Classic"],
            ScriptureLaw::ShadowVeil => &["Veil Scripture", "Shade Canon", "Mist Sutra"],
            ScriptureLaw::TribulationWard => &["Ward Classic", "Aegis Sutra", "Sky Canon"],
            ScriptureLaw::AlchemyFlame => &["Cauldron Sutra", "Ember Canon", "Pill Classic"],
            ScriptureLaw::Balanced => &["Breath Sutra", "Circulation Canon", "Dao Classic"],
        }
    } else {
        match delivery {
            ArtDelivery::SingleStrike => &["Severance", "Thrust", "Execution", "Piercer"],
            ArtDelivery::CleaveArc => &["Horizon Cleave", "Moon Sweep", "Reaping Arc"],
            ArtDelivery::PiercingLine => &["Sky Beam", "Lance Wave", "Heaven Ray"],
            ArtDelivery::NovaRing => &["World Burst", "Shock Ring", "Domain Pulse"],
            ArtDelivery::TargetedBlast => &["Cataclysm", "Falling Star", "Ruin Bloom"],
            ArtDelivery::DashThrough => &["Flash-Step", "Shadow Pass", "Gale Stride"],
            ArtDelivery::ChainArc => &["Storm Arc", "Jumping Bolt", "Net of Heaven"],
            ArtDelivery::SelfPulse => &["Lotus Breath", "Aegis Pulse", "Still Heart"],
        }
    };
    let prefix_pool: &[&str] = if spec.vows.contains(&ArtVow::BloodSacrifice)
        || spec.vows.contains(&ArtVow::DesperateDao)
        || spec.reverse_circulated
    {
        &["Blood-Oath", "Forbidden", "Inverted", "Heaven-Defying"]
    } else {
        &["Nine-Fold", "Ancient", "Silent", "Profound", "Peerless"]
    };
    let e_w = elem_words[(variant as usize) % elem_words.len()];
    let d_w = dao_words[((variant / 2) as usize) % dao_words.len()];
    let f_w = form_words[((variant / 3) as usize) % form_words.len()];
    let use_prefix = (variant % 3) == 1 || spec.reverse_circulated;
    let raw_name = if use_prefix {
        let p_w = prefix_pool[(variant as usize) % prefix_pool.len()];
        format!("{p_w} {e_w} {f_w}")
    } else {
        format!("{e_w} {d_w} {f_w}")
    };
    let name: String = raw_name.chars().take(40).collect();

    let calls: &[&str] = if spec.kind == CustomArtKind::CultivationMethod {
        &["CIRCULATE!", "STILL THE DAO!", "HEAVEN BREATH!", "ORIGIN TURN!"]
    } else {
        match delivery {
            ArtDelivery::SingleStrike => &["SEVER!", "BREAK!", "FALL!", "ONE CUT!"],
            ArtDelivery::CleaveArc => &["SWEEP ALL!", "PART THE SKY!", "MOON CLEAVE!"],
            ArtDelivery::PiercingLine => &["PIERCE HEAVEN!", "BEGONE!", "LINE OF RUIN!"],
            ArtDelivery::NovaRing => &["SCATTER!", "BACK, ANTS!", "SHATTER!"],
            ArtDelivery::TargetedBlast => &["RUIN FALLS!", "ASH TO ASH!", "DESCEND!"],
            ArtDelivery::DashThrough => &["FLASH!", "TOO SLOW!", "SHADOW PASS!"],
            ArtDelivery::ChainArc => &["JUDGEMENT!", "STRIKE ALL!", "TEMPEST!"],
            ArtDelivery::SelfPulse => &["STAND FIRM!", "UNBROKEN!", "PURE HEART!"],
        }
    };
    let call_raw = calls[(variant as usize) % calls.len()];
    let callout: String = call_raw.chars().take(24).collect();
    (name, callout)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomTechniqueDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub effect: TechniqueEffect,
    pub qi_cost: i32,
    pub damage: Option<IntRange>,
    pub heal: i32,
    pub range: i32,
    pub accuracy_bonus: i32,
    pub min_realm: Option<String>,
    pub element: Option<Element>,
    pub dao: Option<String>,
    pub meridian: Option<String>,
    pub grade: String,
    pub perfection: u8,
    pub flaws: Vec<ArtFlaw>,
    pub creator_name: String,
    pub revisions: u8,
    #[serde(default)]
    pub delivery: ArtDelivery,
    #[serde(default)]
    pub payloads: Vec<ArtPayload>,
    #[serde(default)]
    pub vows: Vec<ArtVow>,
    #[serde(default = "default_power_scale")]
    pub power_scale: u16,
    #[serde(default)]
    pub vfx_motif: ArtVfxMotif,
    #[serde(default)]
    pub vfx_color: u8,
    #[serde(default)]
    pub callout: String,
    #[serde(default)]
    pub budget_used: u32,
    #[serde(default)]
    pub budget_cap: u32,
    #[serde(default)]
    pub practice_uses: u32,
    #[serde(default)]
    pub evolution_milestone: String,
    #[serde(default)]
    pub secondary_dao: Option<String>,
    #[serde(default)]
    pub fused_from: Vec<String>,
    #[serde(default)]
    pub fame_kills: u32,
}

fn default_power_scale() -> u16 {
    100
}

impl CustomTechniqueDef {
    pub fn to_technique_def(&self) -> TechniqueDef {
        let cost_mod = if self.flaws.contains(&ArtFlaw::LeakyQiCost) { 2 } else { 0 };
        let barehand = self.vows.contains(&ArtVow::BarehandOnly);
        TechniqueDef {
            id: self.id.clone(),
            name: self.name.clone(),
            description: self.description.clone(),
            effect: self.effect,
            qi_cost: if barehand && self.qi_cost == 0 { 0 } else { (self.qi_cost + cost_mod).max(0) },
            damage: self.damage,
            heal: self.heal,
            range: self.range,
            accuracy_bonus: self.accuracy_bonus,
            min_realm: self.min_realm.clone(),
            element: self.element,
            dao: self.dao.clone(),
            evolved_name: Some(format!("Dao Essence: {}", self.name)),
            evolutions: Vec::new(),
            meridian: self.meridian.clone(),
            source: "custom".to_string(),
        }
    }

    pub fn resolved_vfx_color(&self) -> u8 {
        if self.vfx_color != 0 {
            return self.vfx_color;
        }
        default_color_for_element(self.element, self.dao.as_deref())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomMethodDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub element: Element,
    pub progress_percent: u32,
    pub qi_bonus: i32,
    pub breakthrough_bonus: i32,
    pub max_realm: String,
    pub grade: String,
    pub perfection: u8,
    pub flaws: Vec<ArtFlaw>,
    pub creator_name: String,
    pub revisions: u8,
    #[serde(default)]
    pub meridian_focus: Vec<String>,
    #[serde(default)]
    pub dao_law: ScriptureLaw,
    #[serde(default)]
    pub reverse_circulated: bool,
    #[serde(default)]
    pub evolution_milestone: String,
    #[serde(default)]
    pub vfx_motif: ArtVfxMotif,
    #[serde(default)]
    pub vfx_color: u8,
    #[serde(default)]
    pub callout: String,
    #[serde(default)]
    pub budget_used: u32,
    #[serde(default)]
    pub budget_cap: u32,
}

impl CustomMethodDef {
    pub fn to_method_def(&self) -> CultivationMethodDef {
        CultivationMethodDef {
            id: self.id.clone(),
            name: self.name.clone(),
            description: self.description.clone(),
            element: self.element,
            progress_percent: self.progress_percent,
            qi_bonus: self.qi_bonus,
            breakthrough_bonus: self.breakthrough_bonus,
            max_realm: self.max_realm.clone(),
            source: "custom".to_string(),
        }
    }
}

pub fn default_color_for_element(element: Option<Element>, dao: Option<&str>) -> u8 {
    match (element, dao) {
        (_, Some("thunder")) => 30,
        (_, Some("blood")) => 26,
        (Some(Element::Fire), _) => 26,
        (Some(Element::Water), _) => 30,
        (Some(Element::Wood), _) => 22,
        (Some(Element::Earth), _) => 28,
        (Some(Element::Metal), _) => 29,
        _ => 30,
    }
}

#[derive(Resource, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomArtsRegistry {
    pub next_id: u32,
    pub techniques: BTreeMap<String, CustomTechniqueDef>,
    pub methods: BTreeMap<String, CustomMethodDef>,
    pub next_forge_day: u32,
    pub forge_attempts: u32,
    #[serde(default)]
    pub cooldown_until: BTreeMap<String, u64>,
}

impl Default for CustomArtsRegistry {
    fn default() -> Self {
        Self {
            next_id: 1,
            techniques: BTreeMap::new(),
            methods: BTreeMap::new(),
            next_forge_day: 0,
            forge_attempts: 0,
            cooldown_until: BTreeMap::new(),
        }
    }
}

pub fn ensure_custom_arts_registry(world: &mut World) {
    if world.get_resource::<CustomArtsRegistry>().is_none() {
        world.insert_resource(CustomArtsRegistry::default());
    }
}

pub fn custom_technique_def(world: &World, id: &str) -> Option<CustomTechniqueDef> {
    world
        .get_resource::<CustomArtsRegistry>()
        .and_then(|r| r.techniques.get(id).cloned())
}

pub fn active_custom_method(world: &World, actor: Entity) -> Option<CustomMethodDef> {
    let mid = world.get::<Cultivation>(actor)?.method.as_ref()?;
    world
        .get_resource::<CustomArtsRegistry>()
        .and_then(|r| r.methods.get(mid).cloned())
}

pub fn resolve_technique(world: &World, id: &str) -> Option<TechniqueDef> {
    if let Some(t) = world.resource::<crate::content::ContentRegistry>().techniques.get(id) {
        return Some(t.clone());
    }
    world
        .get_resource::<CustomArtsRegistry>()
        .and_then(|r| r.techniques.get(id).map(CustomTechniqueDef::to_technique_def))
}

pub fn resolve_method(world: &World, id: &str) -> Option<CultivationMethodDef> {
    if let Some(m) = world.resource::<crate::content::ContentRegistry>().methods.get(id) {
        return Some(m.clone());
    }
    world
        .get_resource::<CustomArtsRegistry>()
        .and_then(|r| r.methods.get(id).map(CustomMethodDef::to_method_def))
}

pub fn technique_flaws(world: &World, id: &str) -> Vec<ArtFlaw> {
    world
        .get_resource::<CustomArtsRegistry>()
        .and_then(|r| r.techniques.get(id))
        .map(|t| t.flaws.clone())
        .unwrap_or_default()
}

pub fn method_flaws(world: &World, id: &str) -> Vec<ArtFlaw> {
    world
        .get_resource::<CustomArtsRegistry>()
        .and_then(|r| r.methods.get(id))
        .map(|m| m.flaws.clone())
        .unwrap_or_default()
}

pub fn apply_technique_flaws(world: &mut World, actor: Entity, id: &str, missed: bool) {
    let flaws = technique_flaws(world, id);
    if flaws.is_empty() {
        return;
    }
    for flaw in flaws {
        match flaw {
            ArtFlaw::QiBacklashOnMiss if missed => {
                if let Some(mut hp) = world.get_mut::<Health>(actor) {
                    hp.current = (hp.current - 3).max(1);
                }
                push_log_seen(world, &[actor], "Your unpolished technique rebounds against your own chest (-3 HP)!");
            }
            ArtFlaw::MeridianStrain => {
                if world.resource_mut::<SimRng>().chance(20) {
                    crate::meridians::injure_random_meridian(world, actor);
                    crate::mishaps::apply_mishap_from_strain(world, actor);
                }
            }
            ArtFlaw::HeartDemonWhisper => {
                crate::cultivation::add_heart_demon(world, actor, 2, 0);
            }
            ArtFlaw::ElementalVulnerability if world.resource_mut::<SimRng>().chance(35) => {
                if let Some(mut hp) = world.get_mut::<Health>(actor) {
                    hp.current = (hp.current - 2).max(1);
                }
                push_log_seen(world, &[actor], "Elemental bleed sears your meridians (-2 HP)!");
            }
            _ => {}
        }
    }
}

pub fn apply_scripture_flaws_and_meridians(world: &mut World, actor: Entity) {
    let Some(method) = active_custom_method(world, actor) else {
        return;
    };
    for m_id in method.meridian_focus.iter().take(2) {
        match m_id.as_str() {
            "heart" => {
                if let Some(mut c) = world.get_mut::<Cultivation>(actor) {
                    c.heart_demon = c.heart_demon.saturating_sub(1);
                }
            }
            "liver" => {
                if let Some(mut tox) = world.get_mut::<PillToxicity>(actor) {
                    tox.0 = tox.0.saturating_sub(1);
                }
            }
            _ => {}
        }
    }
    for flaw in method.flaws {
        match flaw {
            ArtFlaw::MeridianStrain => {
                if world.resource_mut::<SimRng>().chance(6) {
                    crate::meridians::injure_random_meridian(world, actor);
                    push_log_seen(world, &[actor], format!("Flaws in [{}] strain a meridian!", method.name));
                }
            }
            ArtFlaw::HeartDemonWhisper => {
                crate::cultivation::add_heart_demon(world, actor, 1, 0);
            }
            ArtFlaw::ElementalVulnerability => {
                if world.resource_mut::<SimRng>().chance(8) {
                    if let Some(mut hp) = world.get_mut::<Health>(actor) {
                        hp.current = (hp.current - 2).max(1);
                    }
                    push_log_seen(world, &[actor], format!("Unstable qi from [{}] causes elemental bleed (-2 HP)!", method.name));
                }
            }
            ArtFlaw::LeakyQiCost => {
                if let Some(mut qi) = world.get_mut::<Qi>(actor) {
                    qi.current = (qi.current - 1).max(0);
                }
            }
            ArtFlaw::QiBacklashOnMiss => {}
        }
    }
}

pub const MAX_BUDGET_OVERFLOW: u32 = 45;
pub const MAX_ART_REVISIONS: u8 = 5;

pub fn min_score_for_spec(spec: &CustomArtSpec) -> u32 {
    if spec.kind == CustomArtKind::CultivationMethod {
        return 75;
    }
    let delivery = spec.delivery.unwrap_or_else(|| ArtDelivery::from_kind(spec.kind));
    if matches!(
        delivery,
        ArtDelivery::PiercingLine | ArtDelivery::NovaRing | ArtDelivery::TargetedBlast | ArtDelivery::ChainArc
    ) {
        55
    } else {
        25
    }
}

pub fn max_custom_arts_for_realm(realm_ord: u32) -> usize {
    match realm_ord {
        0..=3 => 2,
        4 => 4,
        5 => 6,
        _ => ((realm_ord as usize) * 2 - 4).min(12),
    }
}

pub fn revision_qi_cost(revisions: u8) -> i32 {
    12 + (revisions as i32) * 5
}

pub fn revision_practice_needed(revisions: u8) -> u32 {
    (revisions as u32 + 1) * 3
}

pub fn revision_insight_bypass(revisions: u8) -> u32 {
    90 + (revisions as u32) * 35
}

pub fn domain_comprehension_score(world: &World, actor: Entity, dao: &str, kind: CustomArtKind) -> u32 {
    let dao_pts = world
        .get::<DaoMastery>(actor)
        .and_then(|d| d.daos.get(dao).copied())
        .unwrap_or(0);
    let soul_stage = world.get::<ThreePaths>(actor).map_or(0, |p| p.soul_stage as u32);
    let qi_lv = skill_level(world, actor, SkillId::QiControl) as u32;
    let ins_lv = skill_level(world, actor, SkillId::TalismanInscription) as u32;
    let rel_skill = match (dao, kind) {
        ("sword", _) => skill_level(world, actor, SkillId::Swordplay).max(skill_level(world, actor, SkillId::DualWielding)),
        ("sabre", _) => skill_level(world, actor, SkillId::SabreCleaving),
        ("fist", _) => skill_level(world, actor, SkillId::IronFist).max(skill_level(world, actor, SkillId::HeavyImpact)),
        ("thunder", _) => skill_level(world, actor, SkillId::ThunderMarrow),
        ("seal", _) => skill_level(world, actor, SkillId::ArrayComprehension),
        ("void", _) | (_, CustomArtKind::FootworkLeap) => skill_level(world, actor, SkillId::QinggongLightness).max(skill_level(world, actor, SkillId::SevenStarEvasion)),
        ("blood", _) => skill_level(world, actor, SkillId::OrganButchery),
        ("soul", _) => skill_level(world, actor, SkillId::HeartCalm).max(skill_level(world, actor, SkillId::DivineVigilance)),
        _ => skill_level(world, actor, SkillId::MeridianTempering),
    } as u32;
    dao_pts + rel_skill * 14 + soul_stage * 10 + qi_lv * 5 + ins_lv * 4
}

pub fn grade_for_score(score: u32) -> (&'static str, u8) {
    match score {
        0..=69 => ("mortal", 42),
        70..=159 => ("spirit", 62),
        160..=279 => ("earth", 80),
        280..=429 => ("heaven", 92),
        _ => ("immortal", 100),
    }
}

pub fn predicted_flaw_count(score: u32) -> usize {
    if score >= 180 {
        0
    } else if score >= 110 {
        1
    } else if score >= 55 {
        2
    } else {
        3
    }
}

fn dedup_capped<T: Copy + PartialEq>(items: &[T], cap: usize) -> Vec<T> {
    let mut out = Vec::new();
    for &it in items {
        if !out.contains(&it) {
            out.push(it);
            if out.len() >= cap {
                break;
            }
        }
    }
    out
}

/// Evaluate exact 5-layer Dao Forge budget, overflow flaws, and projected technique/scripture stats.
pub fn evaluate_custom_art_budget(world: &World, actor: Entity, spec: &CustomArtSpec) -> CustomArtForecast {
    let (lore_budget_bonus, lore_comp_bonus, _) = crate::lore_codex::lore_dao_forge_bonuses(world);
    let (manual_cap_bonus, manual_disc) = crate::manuals::manual_dao_forge_bonuses(world, spec);
    let lore_disc = crate::lore_codex::lore_modifier_discount(world, spec) + manual_disc;
    let score = domain_comprehension_score(world, actor, &spec.dao, spec.kind) + lore_comp_bonus;
    let min_score = min_score_for_spec(spec);
    let (realm_ord, heart_demon) = world
        .get::<Cultivation>(actor)
        .map_or((0u32, 0u32), |c| {
            let ord = world
                .resource::<crate::content::ContentRegistry>()
                .realms
                .get(&c.realm)
                .map_or(0, |r| r.order);
            (ord, c.heart_demon)
        });
    let delivery = spec.delivery.unwrap_or_else(|| ArtDelivery::from_kind(spec.kind));
    let payloads: Vec<ArtPayload> = dedup_capped(&spec.payloads, 3)
        .into_iter()
        .filter(|p| p.works_with_delivery(delivery))
        .collect();
    let vows = dedup_capped(&spec.vows, 2);
    let vow_conflict = ArtVow::validate_vows(&vows).err();
    let p_scale = if spec.power_scale == 0 { 100 } else { spec.power_scale.clamp(80, 160) };
    let bonus_range = spec.bonus_range.min(3);
    let extra_qi = spec.extra_qi_cost.min(8);

    let vow_bonus: u32 = vows.iter().map(|v| v.budget_bonus()).sum();
    let reverse_bonus: u32 = if spec.kind == CustomArtKind::CultivationMethod && spec.reverse_circulated { 25 } else { 0 };
    let budget_cap = 38 + score / 2 + realm_ord * 10 + vow_bonus + (extra_qi as u32) * 5 + reverse_bonus + lore_budget_bonus + manual_cap_bonus;

    let is_advanced_delivery = matches!(
        delivery,
        ArtDelivery::PiercingLine | ArtDelivery::NovaRing | ArtDelivery::TargetedBlast | ArtDelivery::ChainArc
    );
    let merid_focus: Vec<String> = spec
        .meridian_focus
        .iter()
        .filter(|m| !m.is_empty())
        .take(2)
        .cloned()
        .collect();
    let merid_cnt = merid_focus.len() as u32;
    let synergy = if spec.kind == CustomArtKind::CultivationMethod {
        None
    } else {
        detect_dao_synergy(&spec.dao, spec.element, delivery, &payloads, &vows)
    };
    let syn_disc = synergy.map_or(0, DaoSynergy::budget_discount);
    let raw_budget_used = if spec.kind == CustomArtKind::CultivationMethod {
        spec.dao_law.budget_cost() + merid_cnt * 12 + if p_scale > 100 { (p_scale - 100) as u32 / 2 } else { 0 }
    } else {
        let p_cost: u32 = payloads.iter().map(|p| p.budget_cost()).sum();
        let scale_cost = if p_scale > 100 { (p_scale - 100) as u32 } else { 0 };
        delivery.budget_cost() + p_cost + scale_cost + (bonus_range as u32) * 10
    };
    let budget_used = raw_budget_used.saturating_sub(lore_disc + syn_disc).max(10);
    let discount_saved = raw_budget_used.saturating_sub(budget_used);

    let overflow = budget_used.saturating_sub(budget_cap);
    let overflow_blocked = overflow > MAX_BUDGET_OVERFLOW;
    let (grade, base_perf) = grade_for_score(score + vow_bonus / 2);
    let flaw_base = predicted_flaw_count(score);
    let extra_flaws = if overflow == 0 { 0 } else { overflow.div_ceil(20).min(2) as usize };
    let flaw_count = (flaw_base + extra_flaws).min(4);
    let perfection = base_perf.saturating_sub((overflow / 4).min(25) as u8).max(25);

    let forge_qi_cost = if spec.kind == CustomArtKind::CultivationMethod {
        28 + (merid_cnt as i32) * 4 + if spec.reverse_circulated { 6 } else { 0 } + (overflow / 10) as i32
    } else {
        16 + (payloads.len() as i32) * 2 + if is_advanced_delivery { 4 } else { 0 } + (overflow / 10) as i32
    };
    let seclusion_days = if spec.kind == CustomArtKind::CultivationMethod { 5 } else { 3 };
    let success_chance_pct = if score >= 220 && overflow == 0 && heart_demon == 0 && !spec.reverse_circulated {
        100u8
    } else {
        (62i32
            + (score / 4).min(30) as i32
            + (realm_ord * 3).min(15) as i32
            - (overflow as i32) * 2
            - (heart_demon / 3).min(25) as i32
            - if spec.reverse_circulated { 12 } else { 0 })
        .clamp(15, 96) as u8
    };

    let barehand = vows.contains(&ArtVow::BarehandOnly);
    let base_qi = if barehand && extra_qi == 0 {
        0
    } else {
        (match delivery {
            ArtDelivery::SingleStrike => 4,
            ArtDelivery::CleaveArc | ArtDelivery::DashThrough => 5,
            ArtDelivery::PiercingLine | ArtDelivery::SelfPulse => 5,
            ArtDelivery::NovaRing | ArtDelivery::TargetedBlast | ArtDelivery::ChainArc => 6,
        }) + extra_qi as i32
    };
    let est_range = (delivery.default_range() + bonus_range as i32 + (score / 110) as i32).clamp(1, 9);
    let raw_min = 5 + (score / 35) as i32;
    let raw_max = 9 + (score / 22) as i32;
    let est_min_dmg = if delivery == ArtDelivery::SelfPulse { 0 } else { (raw_min * p_scale as i32 / 100).max(1) };
    let est_max_dmg = if delivery == ArtDelivery::SelfPulse { 0 } else { (raw_max * p_scale as i32 / 100).max(2) };
    let est_heal = if delivery == ArtDelivery::SelfPulse {
        let base_h = ((8 + (score / 20) as i32) * p_scale as i32 / 100).max(4);
        if payloads.contains(&ArtPayload::LifeSiphon) { base_h * 135 / 100 } else { base_h }
    } else {
        0
    };
    let (est_scripture_speed_pct, est_scripture_qi_bonus, est_scripture_bt_bonus, est_scripture_max_realm) =
        projected_scripture_stats(score, grade, spec.reverse_circulated, &merid_focus);
    let (preview_cells, preview_target) = compute_preview_geometry(delivery, grade, est_range, &payloads);

    CustomArtForecast {
        score,
        min_score,
        budget_cap,
        budget_used,
        overflow,
        overflow_blocked,
        forge_qi_cost,
        seclusion_days,
        success_chance_pct,
        grade: grade.to_string(),
        perfection,
        flaw_count,
        est_qi_cost: base_qi,
        est_range,
        est_min_dmg,
        est_max_dmg,
        est_heal,
        lore_budget_bonus,
        manual_budget_bonus: manual_cap_bonus,
        discount_saved,
        vow_conflict,
        est_scripture_speed_pct,
        est_scripture_qi_bonus,
        est_scripture_bt_bonus,
        est_scripture_max_realm: est_scripture_max_realm.to_string(),
        preview_cells,
        preview_target,
        synergy_id: synergy.map(|s| s.id().to_string()),
        synergy_label: synergy.map(|s| s.label().to_string()),
        synergy_summary: synergy.map(|s| s.summary().to_string()),
    }
}

fn initial_flaws_count(flaw_count: usize, kind: CustomArtKind, seed: u64) -> Vec<ArtFlaw> {
    let mut pool = match kind {
        CustomArtKind::CultivationMethod => vec![
            ArtFlaw::MeridianStrain,
            ArtFlaw::HeartDemonWhisper,
            ArtFlaw::ElementalVulnerability,
            ArtFlaw::LeakyQiCost,
        ],
        _ => vec![
            ArtFlaw::QiBacklashOnMiss,
            ArtFlaw::MeridianStrain,
            ArtFlaw::LeakyQiCost,
            ArtFlaw::HeartDemonWhisper,
        ],
    };
    let mut rng = SimRng::derive(seed, streams::SKILLS);
    let mut out = Vec::new();
    while out.len() < flaw_count && !pool.is_empty() {
        let idx = rng.below(pool.len() as u32) as usize;
        out.push(pool.remove(idx));
    }
    out
}

pub fn handle_inscribed_slip_used(world: &mut World, actor: Entity, item: Entity) -> bool {
    let Some(art_id) = world.get::<ItemInstance>(item).and_then(|i| i.inscribed_art.clone()) else {
        return false;
    };
    ensure_custom_arts_registry(world);
    let (who, is_player) = label(world, actor);
    if let Some(tech) = world.resource::<CustomArtsRegistry>().techniques.get(&art_id).cloned() {
        if world.get::<Techniques>(actor).is_some_and(|t| t.0.contains(&tech.id)) {
            if is_player {
                push_log(world, format!("You already grasp {}.", tech.name));
            }
            return true;
        }
        match world.get_mut::<Techniques>(actor) {
            Some(mut t) => t.0.push(tech.id.clone()),
            None => {
                world.entity_mut(actor).insert(Techniques(vec![tech.id.clone()]));
            }
        }
        push_log_seen(world, &[actor], format!("{} comprehends custom art [{}] ({})!", capitalize(&who), tech.name, tech.grade));
        crate::cultivation::gain_soul_exp(world, actor, 12);
        return true;
    }
    if let Some(method) = world.resource::<CustomArtsRegistry>().methods.get(&art_id).cloned() {
        if let Some(mut cult) = world.get_mut::<Cultivation>(actor) {
            cult.method = Some(method.id.clone());
        }
        push_log_seen(
            world,
            &[actor],
            format!("{} adopts custom scripture [{}] ({})!", capitalize(&who), method.name, method.grade),
        );
        crate::cultivation::gain_soul_exp(world, actor, 15);
        return true;
    }
    false
}

/// If a Nemesis loots/carries an inscribed jade slip, teach its technique to that Nemesis too.
pub fn teach_slip_to_holder_on_pickup(world: &mut World, picker: Entity, item: Entity) {
    let Some(art_id) = world.get::<ItemInstance>(item).and_then(|i| i.inscribed_art.clone()) else {
        return;
    };
    if world.get::<DirectPlayerControl>(picker).is_some() || world.get::<NemesisMark>(picker).is_none() {
        return;
    }
    ensure_custom_arts_registry(world);
    let has_tech = world.resource::<CustomArtsRegistry>().techniques.contains_key(&art_id);
    if has_tech && !world.get::<Techniques>(picker).is_some_and(|t| t.0.contains(&art_id)) {
        match world.get_mut::<Techniques>(picker) {
            Some(mut t) => t.0.push(art_id.clone()),
            None => {
                world.entity_mut(picker).insert(Techniques(vec![art_id.clone()]));
            }
        }
        let day = world.resource::<crate::systems::GameTime>().day() as u32;
        if let Some(mark) = world.get::<NemesisMark>(picker).map(|m| m.0)
            && let Some(rec) = world.resource_mut::<NemesisBoard>().get_mut(mark)
        {
            rec.remember(day, "Plunder", format!("Mastered your stolen scripture [{art_id}]."));
        }
    }
}

#[derive(Debug, Clone)]
pub struct CustomArtView {
    pub id: String,
    pub name: String,
    pub kind_label: String,
    pub grade: String,
    pub perfection: u8,
    pub flaws: Vec<String>,
    pub summary: String,
}

impl crate::sim::Simulation {
    pub fn custom_arts_view(&self) -> Vec<CustomArtView> {
        let Some(reg) = self.world().get_resource::<CustomArtsRegistry>() else { return Vec::new() };
        let mut out = Vec::new();
        for t in reg.techniques.values() {
            let p_str = if t.payloads.is_empty() {
                String::new()
            } else {
                format!(" | {}", t.payloads.iter().map(|p| p.label()).collect::<Vec<_>>().join(", "))
            };
            let v_str = if t.vows.is_empty() {
                String::new()
            } else {
                format!(" | Vow: {}", t.vows.iter().map(|v| v.label()).collect::<Vec<_>>().join(", "))
            };
            out.push(CustomArtView {
                id: t.id.clone(),
                name: t.name.clone(),
                kind_label: t.delivery.label().to_string(),
                grade: t.grade.clone(),
                perfection: t.perfection,
                flaws: t.flaws.iter().map(|f| f.label().to_string()).collect(),
                summary: format!(
                    "{} | {} | Grade {} ({}%){p_str}{v_str}{}",
                    t.dao.as_deref().unwrap_or("qi"),
                    t.vfx_motif.label(),
                    t.grade,
                    t.perfection,
                    if t.flaws.is_empty() { "" } else { " [Flawed]" }
                ),
            });
        }
        for m in reg.methods.values() {
            let rev = if m.reverse_circulated { " [Reverse]" } else { "" };
            out.push(CustomArtView {
                id: m.id.clone(),
                name: m.name.clone(),
                kind_label: "Method".to_string(),
                grade: m.grade.clone(),
                perfection: m.perfection,
                flaws: m.flaws.iter().map(|f| f.label().to_string()).collect(),
                summary: format!(
                    "{} | {}% speed | {}{rev} | Grade {} ({}%)",
                    m.element.label(),
                    m.progress_percent,
                    m.dao_law.label(),
                    m.grade,
                    m.perfection
                ),
            });
        }
        out
    }

    pub fn custom_art_realm_gates(&mut self) -> (bool, bool) {
        let Some(player) = self.player() else {
            return (false, false);
        };
        let ord = self
            .world()
            .get::<Cultivation>(player)
            .and_then(|c| self.content().realms.get(&c.realm))
            .map_or(0, |r| r.order);
        let foundation_ok = self.content().realms.get("foundation_establishment").map_or(3, |r| r.order);
        let core_ok = self.content().realms.get("core_formation").map_or(4, |r| r.order);
        (ord >= foundation_ok, ord >= core_ok)
    }

    pub fn adopt_custom_method(&mut self, art_id: &str) -> Result<String, String> {
        ensure_custom_arts_registry(self.world_mut());
        let player = self.player().ok_or("No active protagonist.")?;
        let name = self
            .world()
            .resource::<CustomArtsRegistry>()
            .methods
            .get(art_id)
            .map(|m| m.name.clone())
            .ok_or("Custom scripture not found.")?;
        if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
            cult.method = Some(art_id.to_string());
        }
        crate::cultivation::recompute_stats(self.world_mut(), player);
        self.push_replay(crate::save::ReplayCommand::AdoptCustomMethod(art_id.to_string()));
        let msg = format!("You switch your active cultivation scripture to [{name}].");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn create_custom_art(&mut self, spec: CustomArtSpec) -> Result<String, String> {
        ensure_custom_arts_registry(self.world_mut());
        let player = self.player().ok_or("No active protagonist.")?;
        let (realm_ord, creator_name) = {
            let world = self.world();
            let reg = self.content();
            let ord = world
                .get::<Cultivation>(player)
                .and_then(|c| reg.realms.get(&c.realm))
                .map_or(0, |r| r.order);
            let cname = world.get::<DisplayName>(player).map_or_else(|| "Wanderer".to_string(), |n| n.0.clone());
            (ord, cname)
        };
        let foundation_ok = self.content().realms.get("foundation_establishment").map_or(3, |r| r.order);
        let core_ok = self.content().realms.get("core_formation").map_or(4, |r| r.order);
        let req = if spec.kind == CustomArtKind::CultivationMethod { core_ok } else { foundation_ok };
        // Gate 1: Realm requirement
        if realm_ord < req {
            return Err(if spec.kind == CustomArtKind::CultivationMethod {
                "Founding an original Cultivation Scripture requires Core Formation or higher.".to_string()
            } else {
                "Creating an original Martial Art requires Foundation Establishment or higher.".to_string()
            });
        }

        // Gate 2: Realm-scaled custom art slot cap
        let (founded_count, next_forge_day, attempts) = {
            let reg = self.world().resource::<CustomArtsRegistry>();
            (reg.techniques.len() + reg.methods.len(), reg.next_forge_day, reg.forge_attempts)
        };
        let art_cap = max_custom_arts_for_realm(realm_ord);
        if founded_count >= art_cap {
            return Err(format!(
                "You have reached your realm's custom art limit ({founded_count}/{art_cap}). Advance your realm to pioneer more arts."
            ));
        }

        // Gate 3: Spiritual sea recovery cooldown
        let cur_day = self.world().resource::<crate::systems::GameTime>().day() as u32;
        if cur_day < next_forge_day {
            let wait = next_forge_day - cur_day;
            return Err(format!(
                "Your spiritual sea is still settling from your last creation (ready in {wait} day(s))."
            ));
        }

        // Gate 4: Minimum Dao comprehension score & vow consistency
        let forecast = evaluate_custom_art_budget(self.world(), player, &spec);
        if let Some(conflict) = &forecast.vow_conflict {
            return Err(conflict.clone());
        }
        if forecast.score < forecast.min_score {
            let what = if spec.kind == CustomArtKind::CultivationMethod {
                "cultivation scripture"
            } else {
                spec.delivery.unwrap_or_else(|| ArtDelivery::from_kind(spec.kind)).label()
            };
            return Err(format!(
                "Insufficient {} comprehension ({}/{}) to pioneer a {what}. Train relevant skills or gather Dao insight first.",
                spec.dao, forecast.score, forecast.min_score
            ));
        }

        // Gate 5: Hard Dao budget overflow ceiling (+45 max)
        if forecast.overflow_blocked {
            return Err(format!(
                "Design exceeds your Dao comprehension ceiling (+{} overflow; max +{MAX_BUDGET_OVERFLOW}). Add Dao Vows, raise Dao Mastery, or trim layers.",
                forecast.overflow
            ));
        }

        // Gate 6: Dynamic Qi cost
        let qi_cur = self.world().get::<Qi>(player).map_or(0, |q| q.current);
        if qi_cur < forecast.forge_qi_cost {
            return Err(format!(
                "Need at least {} Qi to sustain secluded art synthesis.",
                forecast.forge_qi_cost
            ));
        }

        // Comprehension Synthesis Trial (deterministic roll)
        let seed = self.world().resource::<WorldSeed>().0;
        let ticks = self.world().resource::<crate::systems::GameTime>().ticks;
        let roll = SimRng::derive(
            seed ^ (attempts as u64).wrapping_mul(0x9E37_79B9) ^ ticks,
            streams::SKILLS,
        )
        .below(100) as u8;
        self.world_mut().resource_mut::<CustomArtsRegistry>().forge_attempts = attempts.saturating_add(1);

        if roll >= forecast.success_chance_pct {
            let qi_loss = forecast.forge_qi_cost / 2;
            if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
                qi.current = (qi.current - qi_loss).max(0);
            }
            let ppos = self.world().get::<GridPos>(player).copied().unwrap_or(GridPos::new(0, 0));
            let hp_loss = {
                let mut lost = 0;
                if let Some(mut hp) = self.world_mut().get_mut::<Health>(player) {
                    lost = (hp.max * 15 / 100).max(1);
                    hp.current = (hp.current - lost).max(1);
                }
                lost
            };
            crate::cultivation::add_heart_demon(self.world_mut(), player, 8, 0);
            let injured_meridian = if forecast.overflow > 0 || roll >= forecast.success_chance_pct.saturating_add(20) {
                crate::meridians::injure_random_meridian(self.world_mut(), player);
                true
            } else {
                false
            };
            // Consolation insight from failed synthesis.
            if let Some(mut dm) = self.world_mut().get_mut::<DaoMastery>(player) {
                *dm.daos.entry(spec.dao.clone()).or_insert(0) += 12;
            }
            crate::cultivation::gain_soul_exp(self.world_mut(), player, 4);
            self.world_mut().resource_mut::<crate::systems::GameTime>().ticks += crate::systems::TICKS_PER_DAY * 2;
            crate::world_sim::tick_world_sim(self.world_mut());
            let new_day = self.world().resource::<crate::systems::GameTime>().day() as u32;
            self.world_mut().resource_mut::<CustomArtsRegistry>().next_forge_day = new_day + 3;
            {
                let mut pq = self.world_mut().resource_mut::<crate::scene_popups::ScenePopupQueue>();
                pq.push_floating(ppos, "QI BACKLASH!", "danger");
                pq.push_vfx(crate::scene_popups::VfxEvent::CameraPulse {
                    shake_px: 5,
                    duration_ms: 200,
                    flash_slot: 26,
                });
            }
            let merid_note = if injured_meridian { ", meridian strained" } else { "" };
            let msg = format!(
                "Synthesis backlash! After 2d seclusion your {} form collapses ({}% odds, -{qi_loss} Qi, -{hp_loss} HP, +8 Heart Demon{merid_note}). Consolation: +12 Dao insight, +4 Soul Exp.",
                spec.dao, forecast.success_chance_pct
            );
            self.push_replay(crate::save::ReplayCommand::CreateCustomArt(spec));
            push_log(self.world_mut(), msg.clone());
            return Ok(msg);
        }

        // Success! Charge full Qi and advance seclusion days.
        if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
            qi.current = (qi.current - forecast.forge_qi_cost).max(0);
        }
        self.world_mut().resource_mut::<crate::systems::GameTime>().ticks +=
            crate::systems::TICKS_PER_DAY * forecast.seclusion_days as u64;
        crate::world_sim::tick_world_sim(self.world_mut());
        let new_day = self.world().resource::<crate::systems::GameTime>().day() as u32;
        self.world_mut().resource_mut::<CustomArtsRegistry>().next_forge_day = new_day + 5;

        let flaws = initial_flaws_count(
            forecast.flaw_count,
            spec.kind,
            seed ^ self.world().resource::<CustomArtsRegistry>().next_id as u64,
        );
        let clean_name: String = spec.name.trim().chars().take(40).collect();
        let delivery = spec.delivery.unwrap_or_else(|| ArtDelivery::from_kind(spec.kind));
        let art_num = {
            let mut reg = self.world_mut().resource_mut::<CustomArtsRegistry>();
            let n = reg.next_id.max(1);
            reg.next_id = n + 1;
            n
        };
        let title = if clean_name.is_empty() {
            generate_xianxia_art_name(&spec, art_num).0
        } else {
            clean_name
        };
        let element = spec.element.or_else(|| self.content().daos.get(&spec.dao).and_then(|d| d.element));
        let vfx_motif = spec.vfx_motif.unwrap_or_else(|| ArtVfxMotif::infer(delivery, &spec.dao, element));
        let vfx_color = spec.vfx_color;
        let callout: String = spec.callout.trim().chars().take(24).collect();
        let payloads: Vec<ArtPayload> = dedup_capped(&spec.payloads, 3)
            .into_iter()
            .filter(|p| p.works_with_delivery(delivery))
            .collect();
        let vows = dedup_capped(&spec.vows, 2);
        let p_scale = if spec.power_scale == 0 { 100 } else { spec.power_scale.clamp(80, 160) };
        let art_id = format!("custom_art_{art_num}");

        if spec.kind == CustomArtKind::CultivationMethod {
            let merid_focus: Vec<String> = spec
                .meridian_focus
                .iter()
                .filter(|m| !m.is_empty())
                .take(2)
                .cloned()
                .collect();
            let (pct, qi_bonus, breakthrough_bonus, max_realm) =
                projected_scripture_stats(forecast.score, &forecast.grade, spec.reverse_circulated, &merid_focus);
            let fallback_max = if self.content().realms.contains_key(max_realm) {
                max_realm.to_string()
            } else {
                self.content().realm_ladder().last().map_or_else(|| "mortal".to_string(), |r| r.id.clone())
            };
            let mdef = CustomMethodDef {
                id: art_id.clone(),
                name: title.clone(),
                description: format!("Original scripture founded by {creator_name} ({}, Dao of {}).", spec.dao_law.label(), spec.dao),
                element: element.unwrap_or(Element::Earth),
                progress_percent: pct,
                qi_bonus,
                breakthrough_bonus,
                max_realm: fallback_max,
                grade: forecast.grade.clone(),
                perfection: forecast.perfection,
                flaws: flaws.clone(),
                creator_name,
                revisions: 0,
                meridian_focus: merid_focus,
                dao_law: spec.dao_law,
                reverse_circulated: spec.reverse_circulated,
                evolution_milestone: spec.evolution_milestone.trim().chars().take(32).collect(),
                vfx_motif,
                vfx_color,
                callout,
                budget_used: forecast.budget_used,
                budget_cap: forecast.budget_cap,
            };
            self.world_mut().resource_mut::<CustomArtsRegistry>().methods.insert(art_id.clone(), mdef);
            if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                cult.method = Some(art_id.clone());
            }
        } else {
            let effect = delivery.to_effect();
            let damage = if delivery == ArtDelivery::SelfPulse {
                None
            } else {
                Some(IntRange { min: forecast.est_min_dmg, max: forecast.est_max_dmg })
            };
            let tdef = CustomTechniqueDef {
                id: art_id.clone(),
                name: title.clone(),
                description: format!("Forged by {creator_name} ({} along the {} path).", delivery.label(), spec.dao),
                effect,
                qi_cost: forecast.est_qi_cost,
                damage,
                heal: forecast.est_heal,
                range: forecast.est_range,
                accuracy_bonus: 5 + (forecast.score / 45) as i32,
                min_realm: None,
                element,
                dao: Some(spec.dao.clone()),
                meridian: default_meridian_for_art(&spec.dao, element),
                grade: forecast.grade.clone(),
                perfection: forecast.perfection,
                flaws: flaws.clone(),
                creator_name,
                revisions: 0,
                delivery,
                payloads,
                vows,
                power_scale: p_scale,
                vfx_motif,
                vfx_color,
                callout,
                budget_used: forecast.budget_used,
                budget_cap: forecast.budget_cap,
                practice_uses: 0,
                evolution_milestone: String::new(),
                secondary_dao: None,
                fused_from: Vec::new(),
                fame_kills: 0,
            };
            self.world_mut().resource_mut::<CustomArtsRegistry>().techniques.insert(art_id.clone(), tdef);
            match self.world_mut().get_mut::<Techniques>(player) {
                Some(mut ts) => ts.0.push(art_id.clone()),
                None => {
                    self.world_mut().entity_mut(player).insert(Techniques(vec![art_id.clone()]));
                }
            }
        }

        if let Some(ppos) = self.world().get::<GridPos>(player).copied() {
            let mut pq = self.world_mut().resource_mut::<crate::scene_popups::ScenePopupQueue>();
            pq.push_floating(ppos, "ART FORGED!", "breakthrough");
            pq.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: vfx_motif.id().to_string(),
                color_slot: if vfx_color != 0 { vfx_color } else { 29 },
                shockwave: true,
            });
        }
        self.push_replay(crate::save::ReplayCommand::CreateCustomArt(spec));
        let flaw_note = if flaws.is_empty() {
            "flawless comprehension".to_string()
        } else {
            format!("{} flaw(s): {}", flaws.len(), flaws.iter().map(|f| f.label()).collect::<Vec<_>>().join(", "))
        };
        let msg = format!(
            "You forge [{title}] ({}-grade, {}% perfection, budget {}/{}, {flaw_note}) ({}d seclusion, {}% odds)!",
            forecast.grade, forecast.perfection, forecast.budget_used, forecast.budget_cap, forecast.seclusion_days, forecast.success_chance_pct
        );
        crate::tutorial::mark_milestone(self.world_mut(), crate::tutorial::MS_CUSTOM_ART);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn revise_custom_art(&mut self, art_id: &str) -> Result<String, String> {
        ensure_custom_arts_registry(self.world_mut());
        let player = self.player().ok_or("No active protagonist.")?;
        let (is_tech, dao_id, cur_revs, practice_uses, art_name) = {
            let reg = self.world().resource::<CustomArtsRegistry>();
            if let Some(t) = reg.techniques.get(art_id) {
                (true, t.dao.clone().unwrap_or_else(|| "sword".to_string()), t.revisions, t.practice_uses, t.name.clone())
            } else if let Some(m) = reg.methods.get(art_id) {
                (false, m.element.label().to_string(), m.revisions, 0, m.name.clone())
            } else {
                return Err("Custom art not found.".to_string());
            }
        };
        if cur_revs >= MAX_ART_REVISIONS {
            return Err(format!("[{art_name}] has reached its refinement limit ({MAX_ART_REVISIONS}/{MAX_ART_REVISIONS})."));
        }
        let score = domain_comprehension_score(self.world(), player, &dao_id, CustomArtKind::MartialStrike);
        if is_tech {
            let need_p = revision_practice_needed(cur_revs);
            let need_ins = revision_insight_bypass(cur_revs);
            if practice_uses < need_p && score < need_ins {
                return Err(format!(
                    "Field-test [{art_name}] in combat ({practice_uses}/{need_p} uses) or reach {need_ins} Dao comprehension before revising."
                ));
            }
        }
        let qi_cost = revision_qi_cost(cur_revs);
        let qi_cur = self.world().get::<Qi>(player).map_or(0, |q| q.current);
        if qi_cur < qi_cost {
            return Err(format!("Need {qi_cost} Qi to refine [{art_name}]'s flaws."));
        }
        if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
            qi.current -= qi_cost;
        }
        let rev_days = if is_tech { 1u64 } else { 2u64 };
        self.world_mut().resource_mut::<crate::systems::GameTime>().ticks += crate::systems::TICKS_PER_DAY * rev_days;
        crate::world_sim::tick_world_sim(self.world_mut());
        let mut awakened_capstone: Option<String> = None;
        let msg = {
            let mut reg = self.world_mut().resource_mut::<CustomArtsRegistry>();
            if let Some(t) = reg.techniques.get_mut(art_id) {
                let removed = if !t.flaws.is_empty() { Some(t.flaws.remove(0)) } else { None };
                t.perfection = (t.perfection + 8 + (score / 75).min(12) as u8).min(100);
                t.revisions = t.revisions.saturating_add(1);
                if let Some(ref mut d) = t.damage {
                    d.min += 1;
                    d.max += 2;
                }
                if t.heal > 0 {
                    t.heal += 3;
                }
                if t.revisions == MAX_ART_REVISIONS && t.evolution_milestone.is_empty() {
                    let cap_name = match t.delivery {
                        ArtDelivery::SingleStrike | ArtDelivery::CleaveArc => {
                            if let Some(ref mut d) = t.damage {
                                d.min = (d.min * 120 / 100).max(d.min + 1);
                                d.max = (d.max * 120 / 100).max(d.max + 2);
                            }
                            "Heaven-Severing Edge"
                        }
                        ArtDelivery::PiercingLine | ArtDelivery::TargetedBlast => {
                            t.range = (t.range + 1).min(9);
                            "Sky-Rending Expanse"
                        }
                        ArtDelivery::NovaRing => "Grand Domain Pulse",
                        ArtDelivery::DashThrough => {
                            t.range = (t.range + 2).min(9);
                            "Void-Treading Step"
                        }
                        ArtDelivery::ChainArc => "Nine-Heavens Storm",
                        ArtDelivery::SelfPulse => {
                            t.heal = (t.heal * 130 / 100).max(t.heal + 3);
                            "Immortal Lotus Heart"
                        }
                    };
                    t.qi_cost = (t.qi_cost - 1).max(0);
                    t.evolution_milestone = cap_name.to_string();
                    awakened_capstone = Some(cap_name.to_string());
                }
                let (ng, _) = grade_for_score(score.max(t.perfection as u32 * 2));
                t.grade = ng.to_string();
                let cap_note = awakened_capstone
                    .as_ref()
                    .map_or(String::new(), |c| format!(" Awakened Dao Essence: [{c}]!"));
                match removed {
                    Some(f) => format!("You polish [{}], purging [{}] (Perfection {}%, Rev {}/{MAX_ART_REVISIONS}, {rev_days}d).{cap_note}", t.name, f.label(), t.perfection, t.revisions),
                    None => format!("You temper [{}] deeper toward perfection ({}%, Rev {}/{MAX_ART_REVISIONS}, {rev_days}d).{cap_note}", t.name, t.perfection, t.revisions),
                }
            } else if let Some(m) = reg.methods.get_mut(art_id) {
                let removed = if !m.flaws.is_empty() { Some(m.flaws.remove(0)) } else { None };
                m.perfection = (m.perfection + 10).min(100);
                m.revisions = m.revisions.saturating_add(1);
                m.progress_percent += 12;
                m.qi_bonus += 1;
                if m.revisions == MAX_ART_REVISIONS && m.evolution_milestone.is_empty() {
                    m.evolution_milestone = "Eternal Dao Canon".to_string();
                    m.progress_percent += 25;
                    m.qi_bonus += 2;
                    m.breakthrough_bonus += 5;
                    awakened_capstone = Some("Eternal Dao Canon".to_string());
                }
                let (ng, _) = grade_for_score(score.max(m.perfection as u32 * 2));
                m.grade = ng.to_string();
                let cap_note = awakened_capstone
                    .as_ref()
                    .map_or(String::new(), |c| format!(" Awakened Dao Essence: [{c}]!"));
                match removed {
                    Some(f) => format!("You revise scripture [{}], eliminating [{}] ({}% perfection, Rev {}/{MAX_ART_REVISIONS}, {rev_days}d).{cap_note}", m.name, f.label(), m.perfection, m.revisions),
                    None => format!("You elevate scripture [{}] (+12% speed, {}% perfection, Rev {}/{MAX_ART_REVISIONS}, {rev_days}d).{cap_note}", m.name, m.perfection, m.revisions),
                }
            } else {
                return Err("Custom art not found.".to_string());
            }
        };
        if awakened_capstone.is_some()
            && let Some(ppos) = self.world().get::<GridPos>(player).copied()
        {
            self.world_mut()
                .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                .push_floating(ppos, "DAO ESSENCE AWAKENED!", "breakthrough");
        }
        self.push_replay(crate::save::ReplayCommand::ReviseCustomArt(art_id.to_string()));
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn swap_custom_art_payload(
        &mut self,
        art_id: &str,
        old_payload: ArtPayload,
        new_payload: ArtPayload,
    ) -> Result<String, String> {
        ensure_custom_arts_registry(self.world_mut());
        let player = self.player().ok_or("No active protagonist.")?;
        let qi_cur = self.world().get::<Qi>(player).map_or(0, |q| q.current);
        if qi_cur < 8 {
            return Err("Need 8 Qi to re-inscribe a technique payload.".to_string());
        }
        let msg = {
            let mut reg = self.world_mut().resource_mut::<CustomArtsRegistry>();
            let t = reg.techniques.get_mut(art_id).ok_or("Custom martial art not found.")?;
            if t.revisions < 1 {
                return Err(format!("Revise [{}] at least once (Rev 1+) before swapping payloads.", t.name));
            }
            if !t.payloads.contains(&old_payload) {
                return Err(format!("[{}] does not currently carry [{}].", t.name, old_payload.label()));
            }
            if t.payloads.contains(&new_payload) {
                return Err(format!("[{}] already carries [{}].", t.name, new_payload.label()));
            }
            if !new_payload.works_with_delivery(t.delivery) {
                return Err(format!("[{}] is incompatible with {}.", new_payload.label(), t.delivery.label()));
            }
            let diff = new_payload.budget_cost() as i32 - old_payload.budget_cost() as i32;
            let next_budget = (t.budget_used as i32 + diff).max(10) as u32;
            if next_budget > t.budget_cap + MAX_BUDGET_OVERFLOW {
                return Err(format!(
                    "Swapping to [{}] exceeds budget ceiling ({next_budget}/{}).",
                    new_payload.label(),
                    t.budget_cap + MAX_BUDGET_OVERFLOW
                ));
            }
            if let Some(slot) = t.payloads.iter_mut().find(|p| **p == old_payload) {
                *slot = new_payload;
            }
            t.budget_used = next_budget;
            format!(
                "Re-inscribed [{}]: swapped [{}] -> [{}] (-8 Qi, 1d).",
                t.name,
                old_payload.label(),
                new_payload.label()
            )
        };
        if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
            qi.current = (qi.current - 8).max(0);
        }
        self.world_mut().resource_mut::<crate::systems::GameTime>().ticks += crate::systems::TICKS_PER_DAY;
        crate::world_sim::tick_world_sim(self.world_mut());
        self.push_replay(crate::save::ReplayCommand::SwapCustomArtPayload {
            art_id: art_id.to_string(),
            old_payload,
            new_payload,
        });
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Art Fusion (Heji): combine two custom martial techniques into one supreme hybrid art (Core Formation+).
    pub fn fuse_custom_arts(
        &mut self,
        art_a_id: &str,
        art_b_id: &str,
        new_name: Option<&str>,
    ) -> Result<String, String> {
        ensure_custom_arts_registry(self.world_mut());
        let player = self.player().ok_or("No active protagonist.")?;
        let (_, can_core) = self.custom_art_realm_gates();
        if !can_core {
            return Err("Art Fusion (Heji) requires Core Formation or higher.".to_string());
        }
        if art_a_id == art_b_id {
            return Err("Choose two distinct custom martial arts to fuse.".to_string());
        }
        let qi_cur = self.world().get::<Qi>(player).map_or(0, |q| q.current);
        if qi_cur < 24 {
            return Err("Need at least 24 Qi to fuse two Dao arts.".to_string());
        }
        let (a, b) = {
            let reg = self.world().resource::<CustomArtsRegistry>();
            let ta = reg.techniques.get(art_a_id).cloned().ok_or("First martial art not found.")?;
            let tb = reg.techniques.get(art_b_id).cloned().ok_or("Second martial art not found.")?;
            (ta, tb)
        };
        let creator_name = self
            .world()
            .get::<DisplayName>(player)
            .map_or_else(|| "Wanderer".to_string(), |n| n.0.clone());
        let mut merged_payloads = Vec::new();
        for p in a.payloads.iter().chain(b.payloads.iter()).copied() {
            if p.works_with_delivery(a.delivery) && !merged_payloads.contains(&p) {
                merged_payloads.push(p);
                if merged_payloads.len() >= 4 {
                    break;
                }
            }
        }
        let merged_damage = match (a.damage, b.damage) {
            (Some(da), Some(db)) => Some(IntRange {
                min: (((da.min + db.min) / 2) * 125 / 100).max(da.min.max(db.min) + 1),
                max: (((da.max + db.max) / 2) * 125 / 100).max(da.max.max(db.max) + 2),
            }),
            (Some(da), None) => Some(IntRange {
                min: (da.min * 125 / 100).max(da.min + 1),
                max: (da.max * 125 / 100).max(da.max + 2),
            }),
            (None, Some(db)) => Some(IntRange {
                min: (db.min * 125 / 100).max(db.min + 1),
                max: (db.max * 125 / 100).max(db.max + 2),
            }),
            (None, None) => None,
        };
        let merged_heal = if a.delivery == ArtDelivery::SelfPulse {
            (((a.heal.max(b.heal)) * 125) / 100).max(a.heal + 4)
        } else {
            a.heal.max(b.heal)
        };
        let best_grade_rank = |g: &str| match g {
            "mortal" => 0,
            "spirit" => 1,
            "earth" => 2,
            "heaven" => 3,
            "immortal" => 4,
            _ => 0,
        };
        let upgraded_grade = match best_grade_rank(&a.grade).max(best_grade_rank(&b.grade)) + 1 {
            1 => "spirit",
            2 => "earth",
            3 => "heaven",
            _ => "immortal",
        };
        let mut merged_flaws = Vec::new();
        for f in a.flaws.iter().chain(b.flaws.iter()).copied() {
            if !merged_flaws.contains(&f) {
                merged_flaws.push(f);
                break;
            }
        }
        let secondary_dao = match (&a.dao, &b.dao) {
            (Some(da), Some(db)) if da != db => Some(db.clone()),
            (None, Some(db)) => Some(db.clone()),
            _ => None,
        };
        let art_num = {
            let mut reg = self.world_mut().resource_mut::<CustomArtsRegistry>();
            let n = reg.next_id.max(1);
            reg.next_id = n + 1;
            n
        };
        let fused_id = format!("custom_art_{art_num}");
        let clean_name = new_name.map(|s| s.trim().chars().take(40).collect::<String>()).unwrap_or_default();
        let title = if clean_name.is_empty() {
            let spec = CustomArtSpec {
                dao: a.dao.clone().unwrap_or_else(|| "sword".to_string()),
                element: a.element.or(b.element),
                delivery: Some(a.delivery),
                vows: a.vows.clone(),
                ..Default::default()
            };
            format!("{} (Heji)", generate_xianxia_art_name(&spec, art_num + 7).0)
                .chars()
                .take(40)
                .collect()
        } else {
            clean_name
        };
        let callout = if !a.callout.is_empty() { a.callout.clone() } else { b.callout.clone() };
        let fused_def = CustomTechniqueDef {
            id: fused_id.clone(),
            name: title.clone(),
            description: format!("Heji fusion of [{}] and [{}] by {creator_name}.", a.name, b.name),
            effect: a.effect,
            qi_cost: a.qi_cost.max(b.qi_cost).min(12),
            damage: if a.delivery == ArtDelivery::SelfPulse { None } else { merged_damage },
            heal: merged_heal,
            range: a.range.max(b.range),
            accuracy_bonus: a.accuracy_bonus.max(b.accuracy_bonus) + 4,
            min_realm: None,
            element: a.element.or(b.element),
            dao: a.dao.clone(),
            meridian: a.meridian.clone().or_else(|| b.meridian.clone()),
            grade: upgraded_grade.to_string(),
            perfection: a.perfection.max(b.perfection).saturating_add(8).min(100),
            flaws: merged_flaws,
            creator_name,
            revisions: a.revisions.max(b.revisions),
            delivery: a.delivery,
            payloads: merged_payloads,
            vows: a.vows.clone(),
            power_scale: a.power_scale.max(b.power_scale),
            vfx_motif: a.vfx_motif,
            vfx_color: a.vfx_color,
            callout,
            budget_used: a.budget_used.max(b.budget_used),
            budget_cap: a.budget_cap.max(b.budget_cap) + 20,
            practice_uses: a.practice_uses + b.practice_uses,
            evolution_milestone: if !a.evolution_milestone.is_empty() {
                a.evolution_milestone.clone()
            } else {
                b.evolution_milestone.clone()
            },
            secondary_dao,
            fused_from: vec![a.name.clone(), b.name.clone()],
            fame_kills: a.fame_kills + b.fame_kills,
        };
        if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
            qi.current = (qi.current - 24).max(0);
        }
        self.world_mut().resource_mut::<crate::systems::GameTime>().ticks += crate::systems::TICKS_PER_DAY * 4;
        crate::world_sim::tick_world_sim(self.world_mut());
        {
            let mut reg = self.world_mut().resource_mut::<CustomArtsRegistry>();
            reg.techniques.remove(art_a_id);
            reg.techniques.remove(art_b_id);
            reg.techniques.insert(fused_id.clone(), fused_def);
        }
        if let Some(mut ts) = self.world_mut().get_mut::<Techniques>(player) {
            ts.0.retain(|id| id != art_a_id && id != art_b_id);
            ts.0.push(fused_id.clone());
        }
        if let Some(mut sect) = self.world_mut().get_resource_mut::<crate::sect::SectState>() {
            sect.engraved_art_ids.retain(|id| id != art_a_id && id != art_b_id);
        }
        let day = self.world().resource::<crate::systems::GameTime>().day() as u32;
        if let Some(mut ws) = self.world_mut().get_resource_mut::<crate::world_sim::WorldState>() {
            ws.push_chronicle(
                day,
                "Dao Art",
                format!("Fused [{}] and [{}] into the {upgraded_grade}-grade supreme art [{title}]!", a.name, b.name),
            );
        }
        if let Some(ppos) = self.world().get::<GridPos>(player).copied() {
            let mut pq = self.world_mut().resource_mut::<crate::scene_popups::ScenePopupQueue>();
            pq.push_floating(ppos, "DAO FUSION!", "breakthrough");
            pq.push_vfx(crate::scene_popups::VfxEvent::CellBurst {
                cx: ppos.x,
                cy: ppos.y,
                cells: vec![(ppos.x, ppos.y)],
                motif: a.vfx_motif.id().to_string(),
                color_slot: if a.vfx_color != 0 { a.vfx_color } else { 29 },
                shockwave: true,
            });
        }
        self.push_replay(crate::save::ReplayCommand::FuseCustomArts {
            art_a: art_a_id.to_string(),
            art_b: art_b_id.to_string(),
            name: new_name.map(ToString::to_string),
        });
        let msg = format!("Heji complete! Fused [{}] + [{}] into [{title}] ({upgraded_grade}-grade) (-24 Qi, 4d)!", a.name, b.name);
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn transcribe_art_manual(&mut self, art_id: &str) -> Result<Entity, String> {
        ensure_custom_arts_registry(self.world_mut());
        let player = self.player().ok_or("No active protagonist.")?;
        let blank_slip = self
            .world()
            .get::<Inventory>(player)
            .and_then(|inv| {
                inv.items
                    .iter()
                    .copied()
                    .find(|e| self.world().get::<ItemKind>(*e).is_some_and(|k| k.0 == "blank_jade_slip"))
            })
            .ok_or("Carry a blank dao-scripture jade slip to transcribe this art.")?;

        let (art_name, grade) = {
            let reg = self.world().resource::<CustomArtsRegistry>();
            if let Some(t) = reg.techniques.get(art_id) {
                (t.name.clone(), t.grade.clone())
            } else if let Some(m) = reg.methods.get(art_id) {
                (m.name.clone(), m.grade.clone())
            } else {
                return Err("Custom art not found.".to_string());
            }
        };

        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
            inv.items.retain(|e| *e != blank_slip);
        }
        if self.world().get_entity(blank_slip).is_ok() {
            self.world_mut().despawn(blank_slip);
        }

        let slip = self.spawn_item_entity("inscribed_jade_slip", None).map_err(|e| format!("{e}"))?;
        if let Some(mut dn) = self.world_mut().get_mut::<DisplayName>(slip) {
            dn.0 = format!("Jade Slip: {art_name}");
        }
        if let Some(mut inst) = self.world_mut().get_mut::<ItemInstance>(slip) {
            inst.grade = grade;
            inst.inscribed_art = Some(art_id.to_string());
        }
        if let Some(mut inv) = self.world_mut().get_mut::<Inventory>(player) {
            inv.items.push(slip);
        }
        crate::skills::practice(self.world_mut(), player, SkillId::TalismanInscription, 2);
        self.push_replay(crate::save::ReplayCommand::TranscribeArtManual(art_id.to_string()));
        push_log(self.world_mut(), format!("You carve [{art_name}] into a spiritual Jade Slip!"));
        Ok(slip)
    }

    pub fn forget_custom_art(&mut self, art_id: &str) -> Result<String, String> {
        ensure_custom_arts_registry(self.world_mut());
        let player = self.player().ok_or("No active protagonist.")?;
        let (removed_name, was_method) = {
            let mut reg = self.world_mut().resource_mut::<CustomArtsRegistry>();
            if let Some(t) = reg.techniques.remove(art_id) {
                (t.name, false)
            } else if let Some(m) = reg.methods.remove(art_id) {
                (m.name, true)
            } else {
                return Err("Custom art not found.".to_string());
            }
        };
        if was_method {
            let clear_active = self
                .world()
                .get::<Cultivation>(player)
                .is_some_and(|c| c.method.as_deref() == Some(art_id));
            if clear_active {
                if let Some(mut cult) = self.world_mut().get_mut::<Cultivation>(player) {
                    cult.method = None;
                }
                crate::cultivation::recompute_stats(self.world_mut(), player);
            }
        } else if let Some(mut ts) = self.world_mut().get_mut::<Techniques>(player) {
            ts.0.retain(|id| id != art_id);
        }
        if let Some(mut sect) = self.world_mut().get_resource_mut::<crate::sect::SectState>() {
            sect.engraved_art_ids.retain(|id| id != art_id);
        }
        self.push_replay(crate::save::ReplayCommand::ForgetCustomArt(art_id.to_string()));
        let msg = format!("You seal away [{removed_name}], freeing a custom art slot.");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Engrave a custom martial art or scripture onto the Sect Inheritance Stele (max 3),
    /// teaching it immediately to all living disciples and future recruits.
    pub fn engrave_sect_stele(&mut self, art_id: &str) -> Result<String, String> {
        ensure_custom_arts_registry(self.world_mut());
        let (founded, existing_len, already) = {
            let sect = self.world().resource::<crate::sect::SectState>();
            (
                sect.founded,
                sect.engraved_art_ids.len(),
                sect.engraved_art_ids.iter().any(|id| id == art_id),
            )
        };
        if !founded {
            return Err("Found a sect first before engraving an Inheritance Stele.".to_string());
        }
        if already {
            return Err("That art is already engraved on the Sect Inheritance Stele.".to_string());
        }
        if existing_len >= 3 {
            return Err("The Sect Inheritance Stele is full (3/3 arts).".to_string());
        }
        let (art_name, is_method) = {
            let reg = self.world().resource::<CustomArtsRegistry>();
            if let Some(t) = reg.techniques.get(art_id) {
                (t.name.clone(), false)
            } else if let Some(m) = reg.methods.get(art_id) {
                (m.name.clone(), true)
            } else {
                return Err("Custom art not found.".to_string());
            }
        };
        {
            let mut sect = self.world_mut().resource_mut::<crate::sect::SectState>();
            sect.engraved_art_ids.push(art_id.to_string());
            sect.prestige += 8;
        }
        let disciples: Vec<Entity> = self
            .world()
            .iter_entities()
            .filter(|er| er.get::<Dead>().is_none() && er.get::<crate::sect::ColonistAi>().is_some() && er.get::<DirectPlayerControl>().is_none())
            .map(|er| er.id())
            .collect();
        let taught = disciples.len();
        for d in disciples {
            if is_method {
                if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(d) {
                    c.method = Some(art_id.to_string());
                }
                crate::cultivation::recompute_stats(self.world_mut(), d);
            } else {
                match self.world_mut().get_mut::<Techniques>(d) {
                    Some(mut ts) => {
                        if !ts.0.iter().any(|id| id == art_id) {
                            ts.0.push(art_id.to_string());
                        }
                    }
                    None => {
                        self.world_mut().entity_mut(d).insert(Techniques(vec![art_id.to_string()]));
                    }
                }
            }
        }
        let day = self.world().resource::<crate::systems::GameTime>().day() as u32;
        let sect_name = self.world().resource::<crate::sect::SectState>().name.clone();
        if let Some(mut ws) = self.world_mut().get_resource_mut::<crate::world_sim::WorldState>() {
            ws.push_chronicle(
                day,
                "Sect Legacy",
                format!("{sect_name} engraved [{art_name}] onto its Inheritance Stele!"),
            );
        }
        self.push_replay(crate::save::ReplayCommand::EngraveSectStele(art_id.to_string()));
        let msg = format!("Engraved [{art_name}] onto the Sect Inheritance Stele (+8 Prestige, imparted to {taught} disciple(s))!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    /// Directly teach a custom art or scripture to a living Companion or Sect Disciple.
    pub fn teach_custom_art_to_ally(&mut self, art_id: &str, target_sid: u64) -> Result<String, String> {
        ensure_custom_arts_registry(self.world_mut());
        let player = self.player().ok_or("No active protagonist.")?;
        let qi_cur = self.world().get::<Qi>(player).map_or(0, |q| q.current);
        if qi_cur < 6 {
            return Err("Need 6 Qi to impart a Dao art directly.".to_string());
        }
        let target = self
            .world()
            .get_resource::<crate::social::StableIndex>()
            .and_then(|idx| idx.get(StableId(target_sid)))
            .ok_or("Ally not found.")?;
        if target == player || self.world().get::<Dead>(target).is_some() {
            return Err("Invalid ally target.".to_string());
        }
        let is_comp = self.world().get::<Companion>(target).is_some();
        let is_disc = self.world().get::<crate::sect::ColonistAi>(target).is_some();
        if !is_comp && !is_disc {
            return Err("You can only directly teach companions or sect disciples.".to_string());
        }
        let (art_name, is_method) = {
            let reg = self.world().resource::<CustomArtsRegistry>();
            if let Some(t) = reg.techniques.get(art_id) {
                (t.name.clone(), false)
            } else if let Some(m) = reg.methods.get(art_id) {
                (m.name.clone(), true)
            } else {
                return Err("Custom art not found.".to_string());
            }
        };
        if !is_method
            && self
                .world()
                .get::<Techniques>(target)
                .is_some_and(|ts| ts.0.iter().any(|id| id == art_id))
        {
            return Err("That ally already knows this art.".to_string());
        }
        if let Some(mut qi) = self.world_mut().get_mut::<Qi>(player) {
            qi.current = (qi.current - 6).max(0);
        }
        if is_method {
            if let Some(mut c) = self.world_mut().get_mut::<Cultivation>(target) {
                c.method = Some(art_id.to_string());
            }
            crate::cultivation::recompute_stats(self.world_mut(), target);
        } else {
            match self.world_mut().get_mut::<Techniques>(target) {
                Some(mut ts) => ts.0.push(art_id.to_string()),
                None => {
                    self.world_mut().entity_mut(target).insert(Techniques(vec![art_id.to_string()]));
                }
            }
        }
        if is_comp
            && let Some(mut ord) = self.world_mut().get_mut::<crate::companions::CompanionOrder>(target)
        {
            ord.bond_xp = ord.bond_xp.saturating_add(12);
        }
        if is_disc
            && let Some(mut cai) = self.world_mut().get_mut::<crate::sect::ColonistAi>(target)
        {
            cai.loyalty = (cai.loyalty + 6).min(100);
        }
        let tname = self
            .world()
            .get::<DisplayName>(target)
            .map_or_else(|| "your ally".to_string(), |n| n.0.clone());
        if let Some(tp) = self.world().get::<GridPos>(target).copied() {
            self.world_mut()
                .resource_mut::<crate::scene_popups::ScenePopupQueue>()
                .push_floating(tp, "ART IMPARTED!", "qi");
        }
        self.push_replay(crate::save::ReplayCommand::TeachCustomArt {
            art_id: art_id.to_string(),
            target_sid,
        });
        let msg = format!("Imparted [{art_name}] to {tname} (-6 Qi)!");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }

    pub fn rename_custom_art(
        &mut self,
        art_id: &str,
        new_name: &str,
        new_callout: Option<&str>,
    ) -> Result<String, String> {
        ensure_custom_arts_registry(self.world_mut());
        let clean_name: String = new_name.trim().chars().take(40).collect();
        if clean_name.is_empty() {
            return Err("Art name cannot be empty.".to_string());
        }
        let clean_call = new_callout.map(|s| s.trim().chars().take(24).collect::<String>());
        let old_name = {
            let mut reg = self.world_mut().resource_mut::<CustomArtsRegistry>();
            if let Some(t) = reg.techniques.get_mut(art_id) {
                let prev = t.name.clone();
                t.name = clean_name.clone();
                if let Some(ref c) = clean_call {
                    t.callout = c.clone();
                }
                prev
            } else if let Some(m) = reg.methods.get_mut(art_id) {
                let prev = m.name.clone();
                m.name = clean_name.clone();
                if let Some(ref c) = clean_call {
                    m.callout = c.clone();
                }
                prev
            } else {
                return Err("Custom art not found.".to_string());
            }
        };
        self.push_replay(crate::save::ReplayCommand::RenameCustomArt {
            id: art_id.to_string(),
            name: clean_name.clone(),
            callout: clean_call,
        });
        let msg = format!("You rename [{old_name}] to [{clean_name}].");
        push_log(self.world_mut(), msg.clone());
        Ok(msg)
    }
}
