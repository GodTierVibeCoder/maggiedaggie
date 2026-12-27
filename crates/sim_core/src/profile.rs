//! Character profile: everything the profile screen shows about one creature, gathered in one
//! read-only view (identity, body, cultivation, gear, and relationships with reasons).

use crate::components::*;
use crate::social::RelationView;
use crate::sim::Simulation;
use bevy_ecs::prelude::*;

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileView {
    pub entity: Entity,
    pub id: StableId,
    pub name: String,
    /// Species / kind name ("wanderer", "jackal-faced bandit").
    pub species: String,
    pub description: String,
    pub persona: Option<Persona>,
    pub lifespan: Option<u32>,
    pub romance_pref: Option<RomancePref>,
    pub has_portrait: bool,
    pub faction: String,
    pub health: Option<(i32, i32)>,
    pub qi: Option<(i32, i32)>,
    pub progress: Option<(u32, u32)>,
    pub method: Option<(String, String)>,
    pub pill_toxicity: u32,
    pub speed: Option<i32>,
    pub damage_range: Option<(i32, i32)>,
    /// Realm and stage, e.g. "Body Tempering (3rd Layer)".
    pub stage: Option<String>,
    /// Mutation badges: the guaranteed text fallback for deviation overlays.
    pub badges: Vec<String>,
    /// Meridians and dantian with their condition.
    pub internal_parts: Vec<(String, PartCondition)>,
    /// External paper-doll parts (`name, condition, equipped_item_display`).
    pub external_parts: Vec<(String, PartCondition, Option<String>)>,
    pub qi_capacity_pct: u32,
    pub limb_penalties: (i32, i32),
    /// Personality traits: (name, description).
    pub traits: Vec<(String, String)>,
    pub persona_stats: Option<crate::persona_stats::PersonaStats>,
    pub face_veiled: bool,
    pub immortal_visage: bool,
    /// Innate physiques and bloodlines: (name, description).
    pub physiques: Vec<(String, String)>,
    /// Body & Soul cultivation stages.
    pub three_paths: Option<(String, String)>,
    pub heart_demon: u32,
    pub karma: i32,
    pub daos: Vec<(String, u32)>,
    /// Known techniques: `(display_name, qi_cost, notes)`.
    pub techniques: Vec<(String, i32, String)>,
    /// Technique mastery progress bars: `(display_name, tier_exp, tier_span, mastery_label)`.
    pub technique_bars: Vec<(String, u32, u32, String)>,
    pub golden_core: Option<String>,
    pub pending_tribulation: Option<String>,
    /// Awakened skills: `(name, level, xp, xp_next, description)`.
    pub skills: Vec<(String, u16, u32, u32, String)>,
    pub unawakened_skills: usize,
    /// Spirit root name and its cultivation speed percent.
    pub spirit_root: Option<(String, u32)>,
    /// Travels with the player.
    pub companion: bool,
    /// Opinion of the player needed before they'd travel with you (people who could be asked).
    pub recruit_threshold: Option<i32>,
    /// Wielded weapon summary (name, damage) and total armor.
    pub weapon: Option<String>,
    pub armor: i32,
    pub wallet_short: String,
    pub wallet_detail: Vec<(String, u64)>,
    pub carry_load: Option<(f32, f32)>,
    pub carried_items: Vec<String>,
    pub knowledge_bits: u16,
    pub is_player: bool,
    /// How this person feels about the player, if the player isn't them.
    pub toward_player: Option<RelationView>,
    /// How the player feels about them.
    pub from_player: Option<RelationView>,
    /// Other people this person has history with: (name, feelings), strongest first.
    pub relations: Vec<(String, RelationView)>,
    /// Faction reputations ("face"), for the protagonist's profile.
    pub reputation: Vec<(String, i32)>,
    /// Active Heart-Demon Oaths sworn by this person.
    pub active_oaths: Vec<String>,
    /// Revealed/slipped obsession view toward the player: `(obsession, concealment, unmasked, resolution_label, stolen_keepsakes)`.
    pub obsession_view: Option<(u8, u8, bool, Option<String>, Vec<String>)>,
    /// Living personal inner disciples mentored by this master (`name, stage_label`).
    pub personal_disciples: Vec<(String, String)>,
}

impl Simulation {
    /// Profile of any creature (people get persona, portrait, knowledge masking, skills, body paper-doll, and relationships).
    pub fn profile(&mut self, who: Entity) -> Option<ProfileView> {
        let id = *self.world().get::<StableId>(who)?;
        let kind = self.world().get::<CreatureKind>(who)?.0.clone();
        let (species, description) =
            self.content().creatures.get(&kind).map(|d| (d.name.clone(), d.description.clone())).unwrap_or_default();
        let player = self.player();
        let player_id = player.and_then(|p| self.world().get::<StableId>(p).copied());
        let is_player = player == Some(who);
        let cultivation = self.cultivation(who);
        let inventory = self.inventory(who);
        let world = self.world();
        let knowledge_bits = crate::knowledge::effective_knowledge(world, player, who);

        let relations = self
            .relations_of(id)
            .into_iter()
            .filter(|(other, _)| Some(*other) != player_id || is_player)
            .take(8)
            .map(|(other, view)| (self.known_name(other).unwrap_or_else(|| "someone".to_string()), view))
            .collect();
        let reputation = if is_player {
            world.resource::<crate::social::Reputation>().0.iter().map(|(f, v)| (f.clone(), *v)).collect()
        } else {
            Vec::new()
        };
        let mut badges: Vec<String> = cultivation.as_ref().map(|c| c.mutations.iter().map(|m| m.badge.clone()).collect()).unwrap_or_default();
        if let Some(c) = &cultivation {
            badges.extend(c.physiques.iter().map(|p| p.badge.clone()));
            badges.extend(c.wounds.iter().cloned());
        }
        if let Some(grafts) = world.get::<GraftedOrgans>(who) {
            if grafts.chimera_root.is_some() {
                badges.push("Chimera Root".to_string());
            }
            if !grafts.records.is_empty() {
                badges.push("Stolen Qi".to_string());
            }
        }
        if world.get::<MeridianSeal>(who).is_some_and(|s| s.layers > 0) {
            badges.push("Meridians Sealed".to_string());
        }
        if let Some(mishap) = world.get::<QiMishap>(who) {
            if mishap.reversed_turns > 0 {
                badges.push("Reversed Meridians".to_string());
            }
            if mishap.leaky_sword_turns > 0 {
                badges.push("Leaky Sword-Qi".to_string());
            }
        }
        if world.get::<AncientPrisoner>(who).is_some() {
            badges.push("Ancient Sealed Prisoner".to_string());
        }
        let ut = crate::ascension_paths::unbound_flesh_tier_of(world, who);
        if ut >= 1 {
            badges.push(format!("Unbound Flesh {}", crate::ascension_paths::unbound_tier_roman(ut)));
            if crate::ascension_paths::has_hybrid_graft_scar(world, who) {
                badges.push("Hybrid Scar".to_string());
            }
        }
        for ks in crate::cultivation::active_build_keystones(world, who) {
            badges.push(format!("Keystone: {}", ks.label()));
        }
        if let Some((re_elem, re_tier)) = crate::dongfu::dongfu_elemental_resonance(world, who) {
            badges.push(format!("Dongfu {} T{re_tier}", re_elem.label()));
        }
        let physiques = world
            .get::<InnatePhysiques>(who)
            .map(|p| {
                p.0.iter()
                    .filter_map(|id| self.content().physiques.get(id))
                    .map(|d| (d.name.clone(), d.description.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let three_paths = cultivation.as_ref().map(|c| (c.body_stage_label.clone(), c.soul_stage_label.clone()));
        let heart_demon = cultivation.as_ref().map_or(0, |c| c.heart_demon);
        let karma = cultivation.as_ref().map_or(0, |c| c.karma);
        let daos = cultivation.as_ref().map(|c| c.daos.clone()).unwrap_or_default();
        let techniques = cultivation
            .as_ref()
            .map(|c| {
                let tech_exp = world.get::<DaoMastery>(who);
                c.techniques
                    .iter()
                    .map(|t| {
                        let exp = tech_exp.and_then(|d| d.techniques.get(&t.id).copied()).unwrap_or(0);
                        let evo_note = if let Some(evo) = &t.chosen_evolution {
                            format!(" [Evolved: {evo}]")
                        } else if !t.available_evolutions.is_empty() {
                            " [Evolve Ready!]".to_string()
                        } else {
                            String::new()
                        };
                        let note = format!("{}  ({exp}xp){evo_note}", t.mastery_label);
                        (t.name.clone(), t.qi_cost, note)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let technique_bars = cultivation
            .as_ref()
            .map(|c| {
                c.techniques
                    .iter()
                    .map(|t| (t.name.clone(), t.exp, t.next_exp, t.mastery_label.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let golden_core = cultivation.as_ref().and_then(|c| c.golden_core_label.clone());
        let pending_tribulation = cultivation.as_ref().and_then(|c| c.pending_tribulation.clone());
        let external_parts = world
            .get::<Body>(who)
            .map(|b| {
                b.parts
                    .iter()
                    .filter(|p| !p.internal)
                    .map(|p| (p.name.clone(), p.condition, p.equipped.map(|item| crate::items::display_name(world, item))))
                    .collect()
            })
            .unwrap_or_default();
        let mut skills = Vec::new();
        let mut awakened = 0usize;
        if let Some(learned) = world.get::<crate::skills::LearnedSkills>(who) {
            for sid in crate::skills::SkillId::ALL {
                let p = learned.progress(sid);
                if p.level > 0 {
                    awakened += 1;
                    skills.push((
                        sid.name().to_string(),
                        p.level,
                        p.xp,
                        sid.xp_for_next(p.level),
                        format!("[{}] {}", sid.category().label(), sid.description()),
                    ));
                }
            }
            if let Some(sreg) = world.get_resource::<crate::skills::SkillRegistry>() {
                for (&uid, p) in &learned.unique {
                    if p.level > 0
                        && let Some(def) = sreg.get(uid)
                    {
                        skills.push((
                            format!("[Signature] {}", def.name),
                            p.level,
                            p.xp,
                            18 * (p.level as u32) * (p.level as u32),
                            def.description.clone(),
                        ));
                    }
                }
            }
        }
        let unawakened_skills = crate::skills::SkillId::ALL.len().saturating_sub(awakened);
        let wallet_comp = world.get::<Wallet>(who).copied().unwrap_or_default();
        let wallet_short = wallet_comp.short_label();
        let wallet_detail = CurrencyKind::ALL
            .iter()
            .filter_map(|ck| {
                let cnt = wallet_comp.count(*ck);
                (cnt > 0).then(|| (ck.label().to_string(), cnt))
            })
            .collect();
        let carry_load = inventory.as_ref().map(|i| (i.weight, i.capacity));
        let carried_items = inventory
            .as_ref()
            .map(|i| i.carried.iter().take(18).map(|item| item.display_name.clone()).collect())
            .unwrap_or_default();
        let pill_toxicity = world.get::<PillToxicity>(who).map_or(0, |t| t.0);
        let speed = world.get::<Energy>(who).map(|e| e.speed);
        let innate_atk = crate::cultivation::innate_attack_bonus(world, who) as i64;
        let atk_res_pct = crate::gear::equipped_gear_summary(world, who).atk_resonance_pct as i64;
        let res_bonus = (innate_atk * atk_res_pct) / 100;
        let damage_range = inventory
            .as_ref()
            .and_then(|i| {
                i.weapon.as_ref().map(|(_, d)| {
                    let lo = (d.min as i64 + innate_atk + res_bonus).clamp(0, i32::MAX as i64) as i32;
                    let hi = (d.max as i64 + innate_atk + res_bonus).clamp(lo as i64, i32::MAX as i64) as i32;
                    (lo, hi)
                })
            })
            .or_else(|| {
                world.get::<Combat>(who).map(|c| {
                    let lo = (c.damage.min as i64 + res_bonus).clamp(0, i32::MAX as i64) as i32;
                    let hi = (c.damage.max as i64 + res_bonus).clamp(lo as i64, i32::MAX as i64) as i32;
                    (lo, hi)
                })
            });
        let method = cultivation
            .as_ref()
            .and_then(|c| c.method.as_ref().map(|m| (m.clone(), c.element.clone().unwrap_or_else(|| "neutral".to_string()))));
        let reg = self.content();
        let inner_known = (knowledge_bits & crate::knowledge::KNOW_INNER_HEART) != 0;
        let traits = crate::interact::traits_of(world, who)
            .into_iter()
            .map(|t| {
                if let Some(mask_id) = &t.mask_as {
                    if !inner_known
                        && let Some(masked) = reg.traits.get(mask_id)
                    {
                        return (masked.name.clone(), masked.description.clone());
                    }
                    return (format!("{} [Unmasked]", t.name), t.description);
                }
                (t.name, t.description)
            })
            .collect();
        let cur_day = world.resource::<crate::systems::GameTime>().day() as u32;
        let active_oaths = world
            .resource::<crate::oaths::OathLedger>()
            .active_summary_for(id.0, cur_day, world.resource::<crate::social::SocialGraph>());
        let obsession_view = player.filter(|_| !is_player).and_then(|p| {
            let entry = crate::oaths::obsession_toward(world, who, p)?;
            (inner_known || entry.mask_slipped).then(|| {
                let res = entry.resolution.map(|r| match r {
                    crate::oaths::ObsessionResolution::RideOrDie => "Ride-or-Die Partner".to_string(),
                    crate::oaths::ObsessionResolution::Tempered => "Tempered".to_string(),
                    crate::oaths::ObsessionResolution::SecludedFury => "Secluded Fury".to_string(),
                });
                (entry.obsession, entry.concealment, entry.mask_slipped, res, entry.stolen_keepsakes)
            })
        });
        let personal_disciples = world
            .resource::<crate::social::SocialGraph>()
            .relations
            .get(&id.0)
            .map(|rels| {
                rels.iter()
                    .filter(|(_, r)| r.bonds.contains(&crate::social::Bond::Disciple))
                    .filter_map(|(did, _)| {
                        let de = self.entity_by_id(StableId(*did))?;
                        if world.get::<Dead>(de).is_some() || world.get::<crate::sect::ColonistAi>(de).is_some() {
                            return None;
                        }
                        let dname = self.known_name(StableId(*did)).unwrap_or_else(|| "disciple".to_string());
                        let dstage = world
                            .get::<Cultivation>(de)
                            .and_then(|c| reg.realms.get(&c.realm).map(|d| d.stage_label(c.stage)))
                            .unwrap_or_else(|| "Mortal".to_string());
                        Some((dname, dstage))
                    })
                    .collect()
            })
            .unwrap_or_default();

        Some(ProfileView {
            entity: who,
            id,
            name: world.get::<DisplayName>(who).map(|n| n.0.clone()).unwrap_or_default(),
            species,
            description,
            persona: world.get::<Persona>(who).copied(),
            lifespan: crate::family::lifespan_of(world, who),
            romance_pref: world.get::<RomancePref>(who).copied(),
            has_portrait: world.get::<Portrait>(who).is_some(),
            faction: world.get::<Faction>(who).map(|f| f.0.clone()).unwrap_or_default(),
            health: world.get::<Health>(who).map(|h| (h.current, h.max)),
            qi: cultivation.as_ref().map(|c| (c.qi, c.max_qi)),
            progress: cultivation.as_ref().map(|c| (c.progress, c.progress_required)),
            method,
            pill_toxicity,
            speed,
            damage_range,
            stage: cultivation.as_ref().map(|c| c.stage_label.clone()),
            badges,
            internal_parts: crate::meridians::internal_parts(world, who),
            external_parts,
            qi_capacity_pct: crate::meridians::qi_capacity_percent(world, who),
            limb_penalties: crate::meridians::limb_penalties(world, who),
            traits,
            persona_stats: world.get::<crate::persona_stats::PersonaStats>(who).copied(),
            face_veiled: crate::persona_stats::is_face_veiled(world, who),
            immortal_visage: crate::persona_stats::is_immortal_tier(world, who),
            physiques,
            three_paths,
            heart_demon,
            karma,
            daos,
            techniques,
            technique_bars,
            golden_core,
            pending_tribulation,
            skills,
            unawakened_skills,
            spirit_root: world.get::<SpiritRoot>(who).and_then(|r| {
                let primary = self.content().spirit_roots.get(&r.0)?;
                let chimera = world
                    .get::<GraftedOrgans>(who)
                    .and_then(|g| g.chimera_root.as_ref())
                    .and_then(|id| self.content().spirit_roots.get(id));
                let name = match chimera {
                    Some(sec) => format!("{} + {} [Chimera]", primary.name, sec.name),
                    None => primary.name.clone(),
                };
                Some((name, crate::cultivation::root_percent(world, who)))
            }),
            companion: world.get::<Companion>(who).is_some_and(|c| Some(c.leader) == player_id.map(|p| p.0)),
            recruit_threshold: (world.get::<NeutralAi>(who).is_some() && world.get::<Persona>(who).is_some())
                .then(|| crate::interact::recruit_threshold(world, who)),
            weapon: inventory.as_ref().and_then(|i| i.weapon.as_ref().map(|(n, d)| format!("{n} {}-{}", d.min, d.max))),
            armor: inventory.map_or(0, |i| i.armor),
            wallet_short,
            wallet_detail,
            carry_load,
            carried_items,
            knowledge_bits,
            is_player,
            toward_player: player_id.filter(|_| !is_player).and_then(|p| self.relation(id, p)),
            from_player: player_id.filter(|_| !is_player).and_then(|p| self.relation(p, id)),
            relations,
            reputation,
            active_oaths,
            obsession_view,
            personal_disciples,
        })
    }
}
