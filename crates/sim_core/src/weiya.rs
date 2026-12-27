//! Phase 2B (`v0.5.20`): Brutal *Weiya* (Realm Pressure) suppression,
//! 4-source Trump-Card realm-piercing, and non-combat `AuraStance` intimidation.

use crate::ascension_paths::AscensionPathsState;
use crate::components::{
    AuraStance, Companion, CorpsePuppet, CreatureKind, Cultivation, DirectPlayerControl,
    DisplayName, Energy, Faction, HonorDuelist, ItemInstance, ItemKind, Persona, StableId,
};
use crate::content::ContentRegistry;
use crate::dungeon::RealmGuardian;
use crate::grid::GridPos;
use crate::scene_popups::ScenePopupQueue;
use crate::systems::{GameTime, capitalize, label, push_log_seen};
use bevy_ecs::prelude::*;
use std::collections::BTreeMap;

/// Transient per-pair cooldown tracker so non-combat intimidation logs/popups never spam.
#[derive(Resource, Debug, Clone, Default)]
pub struct WeiyaNoticeCooldowns(pub BTreeMap<(u64, u64), u64>);

/// The four approved Trump Cards capable of piercing a `3+` Major Realm *Weiya* barrier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeiyaPierceSource {
    FormationArray,
    ForbiddenBloodTalisman,
    HeavenlyImmortalRelic,
    EnvironmentalCataclysm,
}

impl WeiyaPierceSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::FormationArray => "Formation Array",
            Self::ForbiddenBloodTalisman => "Forbidden Blood Talisman",
            Self::HeavenlyImmortalRelic => "Heavenly Relic",
            Self::EnvironmentalCataclysm => "Environmental Cataclysm",
        }
    }
}

/// Outcome tag from resolving combat *Weiya* suppression between attacker and defender.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeiyaNote {
    Normal,
    Overwhelming,
    Reduced,
    Grazed,
    Deflected,
    Pierced(WeiyaPierceSource),
}

/// Return an entity's effective Major Realm tier (`0 = Mortal` .. `18 = Immortal Monarch`),
/// taking the strongest among Qi cultivation, Ti Xiu Body Tempering, and Pure Soul Sovereign
/// (for player-controlled protagonists holding `AscensionPathsState`).
pub fn effective_major_realm_tier(world: &World, who: Entity) -> u32 {
    let reg = world.resource::<ContentRegistry>();
    let qi_ord = world
        .get::<Cultivation>(who)
        .and_then(|c| reg.realms.get(&c.realm))
        .map_or(0, |r| r.order);
    let mut best = qi_ord;
    if world.get::<DirectPlayerControl>(who).is_some()
        && let Some(ap) = world.get_resource::<AscensionPathsState>()
    {
        // Map Body Tempering tiers 0..=9 onto rough realm equivalents 0..=11 (True Immortal at Body God).
        let body_equiv: u32 = if ap.tixiu.unbound_flesh_tier >= 1 {
            match ap.tixiu.unbound_flesh_tier {
                1 => 13, // Golden Immortal
                2 => 15, // Taiyi Jade Immortal
                3 => 16, // Daluo Golden Immortal
                _ => 18, // Immortal Monarch
            }
        } else {
            match ap.tixiu.realm.tier() {
                0 => 0,
                1 => 1,
                2 => 2,
                3 => 3,
                4 => 4,
                5 => 5,
                6 => 7,
                7 => 9,
                8 => 10,
                _ => 11,
            }
        };
        // Map Soul Sovereign tiers 0..=6 onto rough realm equivalents 0..=11.
        let soul_equiv: u32 = match ap.soul.soul_tier {
            0 => 0,
            1 => 2,
            2 => 4,
            3 => 6,
            4 => 8,
            5 => 10,
            _ => 11,
        };
        best = best.max(body_equiv).max(soul_equiv);
    }
    best
}

/// Read an entity's active [`AuraStance`] (defaults to `Restrained` for peaceful coexistence).
pub fn aura_stance_of(world: &World, who: Entity) -> AuraStance {
    world.get::<AuraStance>(who).copied().unwrap_or(AuraStance::Restrained)
}

/// Set an entity's [`AuraStance`] and announce it cleanly.
pub fn set_aura_stance(world: &mut World, who: Entity, stance: AuraStance) {
    world.entity_mut(who).insert(stance);
    if world.get::<DirectPlayerControl>(who).is_some() {
        push_log_seen(
            world,
            &[who],
            format!("Aura Stance shifted to {}: {}", stance.label(), stance.description()),
        );
        if let Some(pos) = world.get::<GridPos>(who).copied()
            && let Some(mut q) = world.get_resource_mut::<ScenePopupQueue>()
        {
            q.push_floating(pos, format!("Aura: {}", stance.label()), "weiya");
        }
    }
}

/// Check if an item (equipped weapon, thrown relic, or talisman) qualifies as a
/// Heavenly/Immortal/Divine Relic or carries the `"weiya_pierce"` tag.
pub fn weapon_or_item_pierces_weiya(world: &World, item: Entity) -> Option<WeiyaPierceSource> {
    let reg = world.resource::<ContentRegistry>();
    if let Some(kind) = world.get::<ItemKind>(item)
        && let Some(def) = reg.items.get(&kind.0)
        && def.tags.iter().any(|t| t == "weiya_pierce")
    {
        if def.tags.iter().any(|t| t == "forbidden_sacrifice") {
            return Some(WeiyaPierceSource::ForbiddenBloodTalisman);
        }
        return Some(WeiyaPierceSource::HeavenlyImmortalRelic);
    }
    if let Some(inst) = world.get::<ItemInstance>(item) {
        if inst
            .enchantments
            .iter()
            .any(|eid| reg.enchantments.get(eid).is_some_and(|e| e.weiya_pierce))
        {
            return Some(WeiyaPierceSource::HeavenlyImmortalRelic);
        }
        if let Some(g) = reg.grades.get(&inst.grade)
            && g.order >= 3
        {
            return Some(WeiyaPierceSource::HeavenlyImmortalRelic);
        }
    }
    None
}

/// True if `target` is currently pinned inside an active Suppression / Sealing Array.
pub fn target_sealing_array_pierce(world: &World, target: Entity) -> Option<WeiyaPierceSource> {
    crate::sealing::is_suppressed_by_sealing_array_ref(world, target)
        .then_some(WeiyaPierceSource::FormationArray)
}

/// Apply brutal *Weiya* realm-gap damage modification between `attacker` and `defender`.
/// Uses `i64` intermediate math so multi-million Immortal stats never overflow.
pub fn resolve_combat_weiya(
    world: &mut World,
    attacker: Entity,
    defender: Entity,
    post_armor_dmg: i32,
    pre_armor_dmg: i32,
    pierce: Option<WeiyaPierceSource>,
) -> (i32, WeiyaNote) {
    // Mind-Sea inner soul-duels ignore physical realm suppression.
    if world
        .get_resource::<AscensionPathsState>()
        .is_some_and(|ap| ap.xinmo.in_mind_sea)
    {
        return (post_armor_dmg, WeiyaNote::Normal);
    }
    let a_tier = effective_major_realm_tier(world, attacker);
    let d_tier = effective_major_realm_tier(world, defender);
    if a_tier > d_tier {
        let diff = a_tier - d_tier;
        let mult: i64 = match diff {
            1 => 135,
            2 => 180,
            _ => 250,
        };
        let boosted = (((post_armor_dmg.max(1) as i64) * mult + 50) / 100).min(i32::MAX as i64) as i32;
        return (boosted, WeiyaNote::Overwhelming);
    }
    if d_tier > a_tier {
        let gap = d_tier - a_tier;
        let effective_pierce = pierce.or_else(|| target_sealing_array_pierce(world, defender));
        if gap == 1 {
            let scaled = (((post_armor_dmg as i64) * 55 + 50) / 100) as i32;
            let amt = scaled.max(if post_armor_dmg > 0 { 1 } else { 0 });
            return (amt, WeiyaNote::Reduced);
        } else if gap == 2 {
            let scaled = (((post_armor_dmg as i64) * 15 + 50) / 100) as i32;
            let amt = scaled.max(if pre_armor_dmg > 0 { 1 } else { 0 });
            return (amt, WeiyaNote::Grazed);
        } else {
            // 3+ Major Realms higher: total Weiya deflection unless pierced by a Trump Card!
            let dpos = world.get::<GridPos>(defender).copied();
            if let Some(src) = effective_pierce {
                let pierced_amt = post_armor_dmg
                    .max(pre_armor_dmg / 3)
                    .max(12);
                let (d_name, _) = label(world, defender);
                push_log_seen(
                    world,
                    &[attacker, defender],
                    format!(
                        "{} tears straight through {}'s Realm Pressure ({} damage)!",
                        src.label(),
                        d_name,
                        pierced_amt
                    ),
                );
                if let Some(p) = dpos
                    && let Some(mut q) = world.get_resource_mut::<ScenePopupQueue>()
                {
                    q.push_floating(p, format!("-{pierced_amt} (Pierced!)"), "pierce");
                }
                return (pierced_amt, WeiyaNote::Pierced(src));
            }
            let (d_name, _) = label(world, defender);
            push_log_seen(
                world,
                &[attacker, defender],
                format!(
                    "The strike shatters harmlessly against {}'s crushing Realm Pressure (Weiya)!",
                    d_name
                ),
            );
            if let Some(p) = dpos
                && let Some(mut q) = world.get_resource_mut::<ScenePopupQueue>()
            {
                q.push_floating(p, "0 (Weiya!)", "weiya");
            }
            return (0, WeiyaNote::Deflected);
        }
    }
    (post_armor_dmg, WeiyaNote::Normal)
}

/// True if `subject` should cower/hesitate/flee before `overlord`'s **unleashed** *Weiya* aura.
pub fn is_intimidated_by(world: &World, subject: Entity, overlord: Entity) -> bool {
    if subject == overlord {
        return false;
    }
    if aura_stance_of(world, overlord) != AuraStance::Unleashed {
        return false;
    }
    // Mindless constructs, honor duelists, and sealed realm bosses do not flee in terror.
    if world.get::<CorpsePuppet>(subject).is_some()
        || world.get::<crate::components::ConstructPuppet>(subject).is_some()
        || world.get::<HonorDuelist>(subject).is_some()
        || world.get::<RealmGuardian>(subject).is_some()
        || world.get::<CreatureKind>(subject).is_some_and(|k| {
            matches!(k.0.as_str(), "bronze_puppet" | "jade_automaton_puppet" | "star_golem_puppet")
        })
    {
        return false;
    }
    let (Some(sp), Some(op)) = (world.get::<GridPos>(subject), world.get::<GridPos>(overlord)) else {
        return false;
    };
    let presence = world
        .get::<crate::persona_stats::PersonaStats>(overlord)
        .map_or(50, |s| s.presence);
    let weiya_bonus = crate::titles_epithets::active_epithet_modifiers(world, overlord).weiya_bonus;
    let max_rad = if presence >= 85 || weiya_bonus >= 3 { 7 } else { 6 };
    if sp.chebyshev(*op) > max_rad {
        return false;
    }
    let o_tier = effective_major_realm_tier(world, overlord);
    let s_tier = effective_major_realm_tier(world, subject);
    let req_gap = if weiya_bonus >= 3 { 1 } else { 2 };
    o_tier >= s_tier + req_gap
}

/// Rate-limited floating popup & log when a hostile creature cowers before an unleashed aura.
pub fn maybe_emit_intimidation_popup(world: &mut World, subject: Entity, overlord: Entity) {
    let now = world.resource::<GameTime>().ticks;
    let s_id = world.get::<StableId>(subject).map_or(0, |s| s.0);
    let o_id = world.get::<StableId>(overlord).map_or(0, |s| s.0);
    let ready = {
        let cd = world
            .get_resource::<WeiyaNoticeCooldowns>()
            .and_then(|m| m.0.get(&(s_id, o_id)).copied())
            .unwrap_or(0);
        now >= cd
    };
    if !ready {
        return;
    }
    if world.get_resource::<WeiyaNoticeCooldowns>().is_none() {
        world.insert_resource(WeiyaNoticeCooldowns::default());
    }
    world
        .resource_mut::<WeiyaNoticeCooldowns>()
        .0
        .insert((s_id, o_id), now + 30);

    let (s_name, _) = label(world, subject);
    let (o_name, o_is_player) = label(world, overlord);
    let whose = if o_is_player {
        "your".to_string()
    } else {
        format!("{o_name}'s")
    };
    push_log_seen(
        world,
        &[subject, overlord],
        format!("{} trembles before {whose} unleashed Realm Pressure and backs away!", capitalize(&s_name)),
    );
    if let Some(pos) = world.get::<GridPos>(subject).copied()
        && let Some(mut q) = world.get_resource_mut::<ScenePopupQueue>()
    {
        q.push_floating(pos, "Cowers! (Weiya)", "weiya");
    }
}

/// When the player moves near a hostile/non-allied `Unleashed` overlord `2+` Major Realms higher,
/// emit a subtle crushing-aura warning, optionally stagger energy (unless Willpower >= 85), and
/// grant a chance to temper `+1 Willpower` for enduring `3+`-realm pressure.
pub fn check_player_overlord_pressure(world: &mut World, mover: Entity) {
    if world.get::<DirectPlayerControl>(mover).is_none() {
        return;
    }
    let Some(mpos) = world.get::<GridPos>(mover).copied() else { return };
    let m_tier = effective_major_realm_tier(world, mover);
    let m_fac = world.get::<Faction>(mover).map(|f| f.0.clone()).unwrap_or_default();
    let m_sid = world.get::<StableId>(mover).map_or(0, |s| s.0);
    let now = world.resource::<GameTime>().ticks;

    let overlord: Option<(Entity, u32, String)> = {
        let mut q = world.query_filtered::<(
            Entity,
            &StableId,
            &GridPos,
            &Faction,
            Option<&Companion>,
            Option<&Persona>,
            &DisplayName,
        ), Without<crate::components::Dead>>();
        let mut found = None;
        for (e, _sid, pos, fac, comp, _pers, dn) in q.iter(world) {
            if e == mover || fac.0 == m_fac || comp.is_some_and(|c| c.leader == m_sid) {
                continue;
            }
            if pos.chebyshev(mpos) > 4 {
                continue;
            }
            if aura_stance_of(world, e) != AuraStance::Unleashed {
                continue;
            }
            let o_tier = effective_major_realm_tier(world, e);
            if o_tier >= m_tier + 2 {
                found = Some((e, o_tier - m_tier, dn.0.clone()));
                break;
            }
        }
        found
    };
    let Some((ov_e, gap, ov_name)) = overlord else { return };
    let ov_sid = world.get::<StableId>(ov_e).map_or(0, |s| s.0);
    let ready = world
        .get_resource::<WeiyaNoticeCooldowns>()
        .and_then(|m| m.0.get(&(m_sid, ov_sid)).copied())
        .is_none_or(|cd| now >= cd);
    if !ready {
        return;
    }
    if world.get_resource::<WeiyaNoticeCooldowns>().is_none() {
        world.insert_resource(WeiyaNoticeCooldowns::default());
    }
    world
        .resource_mut::<WeiyaNoticeCooldowns>()
        .0
        .insert((m_sid, ov_sid), now + 45);

    push_log_seen(
        world,
        &[mover, ov_e],
        format!("{ov_name}'s unleashed Realm Pressure presses heavily upon you!"),
    );
    if let Some(mut q) = world.get_resource_mut::<ScenePopupQueue>() {
        q.push_floating(mpos, "Crushing Aura!", "weiya");
    }
    let willpower = world
        .get::<crate::persona_stats::PersonaStats>(mover)
        .map_or(50, |s| s.willpower);
    if gap >= 3 && willpower < 85
        && let Some(mut en) = world.get_mut::<Energy>(mover)
    {
        en.current -= 15;
    }
    if gap >= 3 && world.resource_mut::<crate::rng::SimRng>().chance(22) {
        crate::persona_stats::grow_persona_stat(
            world,
            mover,
            crate::persona_stats::PersonaAttr::Willpower,
            1,
            "enduring overwhelming Realm Pressure",
        );
    }
}
