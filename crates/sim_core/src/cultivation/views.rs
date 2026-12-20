use super::*;

// ---------------------------------------------------------------------------
// Views
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TechniqueView {
    pub slot: u8,
    pub id: String,
    pub name: String,
    pub mastery_label: String,
    pub exp: u32,
    pub next_exp: u32,
    pub chosen_evolution: Option<String>,
    pub available_evolutions: Vec<(u8, String, String)>,
    pub description: String,
    pub effect: TechniqueEffect,
    pub qi_cost: i32,
    pub range: i32,
    /// Why it can't be used at all right now (realm too low, not enough qi), if so.
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MutationView {
    pub name: String,
    pub badge: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CultivationView {
    pub realm: String,
    /// Realm and stage, e.g. "Qi Condensation (3rd Layer)".
    pub stage_label: String,
    pub stage: u8,
    pub stage_count: u8,
    /// "mortal" or "immortal".
    pub tier: String,
    pub next_realm: Option<String>,
    pub qi: i32,
    pub max_qi: i32,
    /// Progress within the current stage.
    pub progress: u32,
    pub progress_required: u32,
    pub method: Option<String>,
    pub element: Option<String>,
    /// Breakthrough success chance if an attempt is possible right now.
    pub breakthrough_chance: Option<u32>,
    /// Reason a breakthrough isn't possible right now.
    pub breakthrough_blocked: Option<String>,
    pub golden_core_label: Option<String>,
    pub pending_tribulation: Option<String>,
    pub body_stage_label: String,
    pub soul_stage_label: String,
    pub heart_demon: u32,
    pub karma: i32,
    pub physiques: Vec<MutationView>,
    pub daos: Vec<(String, u32)>,
    pub wounds: Vec<String>,
    pub techniques: Vec<TechniqueView>,
    pub mutations: Vec<MutationView>,
    pub meditating: bool,
}

impl crate::sim::Simulation {
    /// Cultivation state of a creature, for UIs.
    pub fn cultivation(&mut self, creature: Entity) -> Option<CultivationView> {
        let world = self.world_mut();
        let breakthrough_blocked = validate_breakthrough(world, creature).err();
        let world: &World = world;
        let cult = world.get::<Cultivation>(creature)?.clone();
        let qi = world.get::<Qi>(creature).copied().unwrap_or(Qi { current: 0, max: 0 });
        let reg = world.resource::<ContentRegistry>();
        let realm = reg.realms.get(&cult.realm)?;
        let method = cult.method.as_ref().and_then(|m| crate::dao_creation::resolve_method(world, m));
        let breakthrough_chance =
            if breakthrough_blocked.is_none() { breakthrough_chance(world, creature) } else { None };
        let known = world.get::<Techniques>(creature).map(|t| t.0.clone()).unwrap_or_default();
        let dm = world.get::<DaoMastery>(creature);
        let order = realm.order;
        let techniques = known
            .iter()
            .enumerate()
            .filter_map(|(i, id)| {
                let t_owned = crate::dao_creation::resolve_technique(world, id)?;
                let t = &t_owned;
                let needed = t.min_realm.as_ref().and_then(|r| reg.realms.get(r));
                let cost = technique_cost(world, creature, t);
                let exp = dm.and_then(|d| d.techniques.get(id).copied()).unwrap_or(0);
                let (m_tier, m_label) = mastery_tier(exp);
                let (tier_exp, tier_span) = mastery_progress_bar(exp);
                let evo_opt = chosen_evolution(world, creature, t);
                let chosen_evolution = evo_opt.map(|e| e.name.clone());
                let available_evolutions = if m_tier >= 4 && evo_opt.is_none() {
                    t.evolutions
                        .iter()
                        .enumerate()
                        .map(|(idx, e)| (idx as u8, e.name.clone(), e.description.clone()))
                        .collect()
                } else {
                    Vec::new()
                };
                let shown_name = technique_display_name(world, creature, t);
                let eff_range = technique_range(world, creature, t);
                let meridian = t.meridian.as_ref().and_then(|p| crate::meridians::part_condition(world, creature, p));
                let blocked = match (needed, meridian) {
                    (Some(r), _) if r.order > order => Some(format!("requires {}", r.name)),
                    (_, Some((name, c))) if matches!(c, PartCondition::Damaged | PartCondition::Severed) => {
                        Some(format!("{name} {}", c.label()))
                    }
                    _ if qi.current < cost => Some(format!("needs {cost} qi")),
                    _ => None,
                };
                Some(TechniqueView {
                    slot: i as u8,
                    id: id.clone(),
                    name: shown_name,
                    mastery_label: m_label.to_string(),
                    exp: tier_exp,
                    next_exp: tier_span,
                    chosen_evolution,
                    available_evolutions,
                    description: t.description.clone(),
                    effect: t.effect,
                    qi_cost: cost,
                    range: eff_range,
                    blocked,
                })
            })
            .collect();
        let mutations = world
            .get::<Mutations>(creature)
            .map(|m| {
                m.0.iter()
                    .filter_map(|id| reg.mutations.get(id))
                    .map(|d| MutationView { name: d.name.clone(), badge: d.badge.clone(), description: d.description.clone() })
                    .collect()
            })
            .unwrap_or_default();
        let physiques = world
            .get::<InnatePhysiques>(creature)
            .map(|p| {
                p.0.iter()
                    .filter_map(|id| reg.physiques.get(id))
                    .map(|d| MutationView { name: d.name.clone(), badge: d.badge.clone(), description: d.description.clone() })
                    .collect()
            })
            .unwrap_or_default();
        let paths = world.get::<ThreePaths>(creature).copied().unwrap_or_default();
        let daos = dm
            .map(|d| {
                d.daos
                    .iter()
                    .filter(|(_, v)| **v > 0)
                    .map(|(k, v)| (reg.daos.get(k).map_or_else(|| k.clone(), |def| def.name.clone()), *v))
                    .collect()
            })
            .unwrap_or_default();
        let wounds = crate::meridians::external_wounds(world, creature)
            .into_iter()
            .map(|(name, c)| {
                let tag = if c == PartCondition::Damaged { "Crippled" } else { "Severed" };
                format!("{tag} {name}")
            })
            .collect();
        let golden_core_label = cult.golden_core_grade.map(|g| golden_core_label(g).to_string());
        let pending_tribulation = world
            .resource::<TribulationState>()
            .active
            .as_ref()
            .and_then(|t| t.pending_realm.as_deref())
            .and_then(|id| reg.realms.get(id))
            .map(|r| r.name.clone());
        Some(CultivationView {
            realm: realm.name.clone(),
            stage_label: realm.stage_label(cult.stage),
            stage: cult.stage,
            stage_count: realm.stages.len() as u8,
            tier: match realm.tier {
                crate::content::Tier::Mortal => "mortal".to_string(),
                crate::content::Tier::Immortal => "immortal".to_string(),
            },
            next_realm: reg.next_realm(&cult.realm).map(|r| r.name.clone()),
            qi: qi.current,
            max_qi: qi.max,
            progress: cult.progress,
            progress_required: realm.progress_per_stage,
            method: method.as_ref().map(|m| m.name.clone()),
            element: method.as_ref().map(|m| m.element.label().to_string()),
            breakthrough_chance,
            breakthrough_blocked,
            golden_core_label,
            pending_tribulation,
            body_stage_label: body_stage_name(paths.body_stage).to_string(),
            soul_stage_label: soul_stage_name(paths.soul_stage).to_string(),
            heart_demon: cult.heart_demon,
            karma: cult.karma,
            physiques,
            daos,
            wounds,
            techniques,
            mutations,
            meditating: world.get::<Meditating>(creature).is_some(),
        })
    }

    /// Whether `creature` could use technique `slot` on `target` right now.
    pub fn technique_usable(&mut self, creature: Entity, slot: u8, target: GridPos) -> Result<(), String> {
        technique_usable(self.world_mut(), creature, slot, target)
    }
}
