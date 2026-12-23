use super::*;
use std::collections::{BTreeMap, BTreeSet};


pub(super) fn is_valid_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

pub(super) fn validate(reg: &ContentRegistry) -> Vec<ContentError> {
    let mut errors = Vec::new();
    let mut err = |origin: &str, msg: String| errors.push(ContentError::new(origin, msg));

    for m in reg.materials.values() {
        if m.density <= 0.0 {
            err(&m.source, format!("material `{}` must have density > 0", m.id));
        }
        if m.drink.is_some() && !m.liquid {
            err(&m.source, format!("material `{}` has a `drink` effect but liquid = false", m.id));
        }
    }
    for f in reg.furniture.values() {
        if f.base_hp <= 0 {
            err(&f.source, format!("furniture `{}` must have base_hp > 0", f.id));
        }
        if !f.default_material.is_empty() && !reg.materials.contains_key(&f.default_material) {
            err(&f.source, format!("furniture `{}` references unknown default_material `{}`", f.id, f.default_material));
        }
    }

    for c in reg.creatures.values() {
        let who = format!("creature `{}`", c.id);
        if c.max_hp <= 0 {
            err(&c.source, format!("{who} must have max_hp > 0"));
        }
        if c.speed <= 0 {
            err(&c.source, format!("{who} must have speed > 0"));
        }
        if c.accuracy > 100 {
            err(&c.source, format!("{who} has accuracy {} (must be 0-100)", c.accuracy));
        }
        if c.sight_radius < 0 {
            err(&c.source, format!("{who} must have sight_radius >= 0"));
        }
        if c.damage.min < 0 {
            err(&c.source, format!("{who} cannot have negative damage"));
        }
        if c.faction.trim().is_empty() {
            err(&c.source, format!("{who} must have a non-empty faction"));
        }
        if let Some(body) = &c.body
            && !reg.body_plans.contains_key(body)
        {
            err(&c.source, format!("{who} uses unknown body plan `{body}`"));
        }
        if let Some(pool) = &c.name_pool
            && !reg.name_pools.contains_key(pool)
        {
            err(&c.source, format!("{who} uses unknown name pool `{pool}`"));
        }
        if c.carry_capacity < 0.0 || !c.carry_capacity.is_finite() {
            err(&c.source, format!("{who} must have a finite, non-negative carry_capacity"));
        }
        for start in c.equipment.iter().chain(&c.inventory) {
            if !reg.items.contains_key(&start.item) {
                err(&c.source, format!("{who} starts with unknown item `{}`", start.item));
            }
        }
        for start in &c.equipment {
            if reg.items.get(&start.item).is_some_and(|i| i.equip.is_none()) {
                err(&c.source, format!("{who} lists `{}` under equipment, but that item has no `equip` slot", start.item));
            }
        }
    }

    for plan in reg.body_plans.values() {
        if plan.parts.is_empty() {
            err(&plan.source, format!("body plan `{}` must have at least one part", plan.id));
        }
        let mut ids = BTreeSet::new();
        for part in &plan.parts {
            if !ids.insert(part.id.as_str()) {
                err(&plan.source, format!("body plan `{}` repeats part id `{}`", plan.id, part.id));
            }
            if part.kind.trim().is_empty() {
                err(&plan.source, format!("body plan `{}` part `{}` needs a kind", plan.id, part.id));
            }
        }
    }

    for i in reg.items.values() {
        let what = format!("item `{}`", i.id);
        if !reg.materials.contains_key(&i.material) {
            err(&i.source, format!("{what} references unknown material `{}`", i.material));
        }
        if let Some(liquid) = &i.liquid {
            match reg.materials.get(liquid) {
                None => err(&i.source, format!("{what} references unknown liquid `{liquid}`")),
                Some(m) if !m.liquid => {
                    err(&i.source, format!("{what} uses `{liquid}` as a liquid, but that material has liquid = false"))
                }
                _ => {}
            }
        }
        if i.weight < 0.0 || !i.weight.is_finite() {
            err(&i.source, format!("{what} must have a finite, non-negative weight"));
        }
        if i.damage.is_some_and(|d| d.min < 0) {
            err(&i.source, format!("{what} cannot have negative damage"));
        }
        if i.equip.as_ref().is_some_and(|k| k.trim().is_empty()) {
            err(&i.source, format!("{what} has an empty `equip` slot"));
        }
        if (i.damage.is_some() || i.armor != 0) && i.equip.is_none() {
            err(&i.source, format!("{what} has damage/armor but no `equip` slot, so it can never be used"));
        }
        if i.on_use.as_ref().is_some_and(|u| u.verb.trim().is_empty()) {
            err(&i.source, format!("{what} has an `on_use` with an empty `verb`"));
        }
        if i.charges.is_some() && i.liquid.is_none() {
            err(&i.source, format!("{what} has `charges` but no `liquid` to hold"));
        }
        if i.thrown_damage.is_some_and(|d| d.min < 0) {
            err(&i.source, format!("{what} cannot have negative thrown_damage"));
        }
        if i.throw_range < 1 {
            err(&i.source, format!("{what} must have throw_range >= 1"));
        }
    }

    for m in reg.mutations.values() {
        if m.badge.trim().is_empty() {
            err(&m.source, format!("mutation `{}` must define a non-empty `badge` (UI fallback)", m.id));
        }
    }

    for pool in reg.name_pools.values() {
        let what = format!("name pool `{}`", pool.id);
        if pool.patterns.is_empty() {
            err(&pool.source, format!("{what} needs at least one pattern"));
        }
        for pattern in &pool.patterns {
            match pattern_placeholders(pattern) {
                Err(msg) => err(&pool.source, format!("{what}: {msg}")),
                Ok(keys) => {
                    for (key, _) in keys {
                        match pool.parts.get(&key) {
                            None => err(&pool.source, format!("{what}: pattern `{pattern}` uses unknown part `{key}`")),
                            Some(list) if list.is_empty() => err(&pool.source, format!("{what}: part `{key}` is empty")),
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    validate_cultivation(reg, &mut err);
    validate_portraits(reg, &mut err);

    for palette in reg.palettes.values() {
        if palette.colors.len() != PALETTE_SIZE {
            err(
                &palette.source,
                format!("palette `{}` defines {} colors; exactly {PALETTE_SIZE} are required", palette.id, palette.colors.len()),
            );
        }
    }

    if reg.biomes.is_empty() {
        err("<content>", "no biomes are defined; at least one `[[biome]]` is required".to_string());
    }
    for b in reg.biomes.values() {
        let what = format!("biome `{}`", b.id);
        if let Some(pool) = &b.place_name_pool
            && !reg.name_pools.contains_key(pool)
        {
            err(&b.source, format!("{what} uses unknown name pool `{pool}`"));
        }
        if let Some(g) = &b.guardian
            && !reg.creatures.contains_key(g)
        {
            err(&b.source, format!("{what} has unknown guardian creature `{g}`"));
        }
        if b.floors == 0 || b.floors > 50 {
            err(&b.source, format!("{what} needs 1-50 floors"));
        }
        if b.palette.len() != PALETTE_SIZE {
            err(
                &b.source,
                format!("{what} defines {} colors in `palette`; exactly {PALETTE_SIZE} are required", b.palette.len()),
            );
        }
        for s in &b.spawns {
            if !reg.creatures.contains_key(&s.creature) {
                err(&b.source, format!("{what} spawns unknown creature `{}`", s.creature));
            }
        }
        for l in &b.loot {
            if !reg.items.contains_key(&l.item) {
                err(&b.source, format!("{what} lists unknown loot item `{}`", l.item));
            }
        }
        if b.creatures_per_room.min < 0 || b.items_per_room.min < 0 {
            err(&b.source, format!("{what} cannot have negative per-room counts"));
        }
        let m = &b.map;
        if m.width < 20 || m.height < 15 {
            err(&b.source, format!("{what} map must be at least 20x15 (got {}x{})", m.width, m.height));
        }
        if m.room_min_size < 3 || m.room_min_size > m.room_max_size {
            err(&b.source, format!("{what} needs 3 <= room_min_size <= room_max_size"));
        }
        if m.room_max_size > m.width.min(m.height) - 3 {
            err(&b.source, format!("{what} room_max_size {} is too large for a {}x{} map", m.room_max_size, m.width, m.height));
        }
        if m.max_rooms == 0 {
            err(&b.source, format!("{what} must allow at least one room"));
        }
        if b.floors > 1 && m.max_rooms < 2 {
            err(&b.source, format!("{what} has several floors, so it needs max_rooms >= 2 (one room for each stair)"));
        }
        match b.kind {
            BiomeKind::Settlement => {
                if b.leads_to.is_empty() {
                    err(&b.source, format!("{what} is a settlement but `leads_to` names no realm"));
                }
                for realm in &b.leads_to {
                    match reg.biomes.get(realm) {
                        Some(r) if r.kind == BiomeKind::Realm => {}
                        Some(_) => err(&b.source, format!("{what} leads to `{realm}`, which is not a realm biome")),
                        None => err(&b.source, format!("{what} leads to unknown biome `{realm}`")),
                    }
                }
            }
            BiomeKind::Realm if !b.leads_to.is_empty() => {
                err(&b.source, format!("{what} is a realm; only settlements have `leads_to`"));
            }
            BiomeKind::Realm => {}
        }
    }
    for d in reg.dialogue.values() {
        if d.lines.is_empty() {
            err(&d.source, format!("dialogue `{}` has no lines", d.id));
        }
        if !DIALOGUE_TOPICS.contains(&d.topic.as_str()) {
            err(&d.source, format!("dialogue `{}` has unknown topic `{}` (expected {})", d.id, d.topic, DIALOGUE_TOPICS.join(", ")));
        }
        for s in &d.speakers {
            if !reg.creatures.contains_key(s) {
                err(&d.source, format!("dialogue `{}` names unknown speaker `{s}`", d.id));
            }
        }
    }
    for t in reg.traits.values() {
        for other in &t.excludes {
            if !reg.traits.contains_key(other) {
                err(&t.source, format!("personality trait `{}` excludes unknown trait `{other}`", t.id));
            }
        }
        if let Some(mask) = &t.mask_as
            && (mask == &t.id || !reg.traits.contains_key(mask))
        {
            err(&t.source, format!("personality trait `{}` has invalid mask_as `{mask}`", t.id));
        }
    }
    if !reg.spirit_roots.is_empty() && !reg.spirit_roots.values().any(|r| r.progress_percent > 0 && r.weight > 0) {
        err("<content>", "at least one spirit root must allow cultivation (progress_percent > 0)".to_string());
    }
    for p in reg.physiques.values() {
        if p.badge.trim().is_empty() {
            err(&p.source, format!("physique `{}` must define a non-empty `badge` (UI fallback)", p.id));
        }
        if p.qi_percent < 10 {
            err(&p.source, format!("physique `{}` qi_percent must be >= 10", p.id));
        }
    }

    let r = &reg.rules;
    let rules_origin = reg.rules_source.as_deref().unwrap_or("<rules>");
    if !(0..=100).contains(&r.explore_low_hp_percent) || r.ai_idle_wait_percent > 100 {
        err(rules_origin, "rules percentages must be 0-100".to_string());
    }
    if r.breakthrough_min_chance < 0 || r.breakthrough_min_chance > r.breakthrough_max_chance || r.breakthrough_max_chance > 100 {
        err(rules_origin, "rules need 0 <= breakthrough_min_chance <= breakthrough_max_chance <= 100".to_string());
    }
    if r.deviation_damage_divisor < 1 {
        err(rules_origin, "rules.deviation_damage_divisor must be >= 1".to_string());
    }

    errors
}

/// Cross-checks for realms, methods, techniques and the content that references them.
fn validate_cultivation(reg: &ContentRegistry, err: &mut impl FnMut(&str, String)) {
    let mut orders = BTreeMap::new();
    for realm in reg.realms.values() {
        let what = format!("realm `{}`", realm.id);
        if let Some(other) = orders.insert(realm.order, realm.id.clone()) {
            err(&realm.source, format!("{what} has the same order {} as realm `{other}`", realm.order));
        }
        if realm.max_qi < 0 || realm.qi_per_meditation < 0 || realm.meditation_hp_regen < 0 {
            err(&realm.source, format!("{what} cannot have negative qi or regeneration values"));
        }
        if realm.breakthrough_chance > 100 || realm.deviation_chance > 100 {
            err(&realm.source, format!("{what} chances must be 0-100"));
        }
        if realm.stages.is_empty() || realm.stages.len() > 32 {
            err(&realm.source, format!("{what} needs 1-32 stages"));
        }
        for m in &realm.deviation_mutations {
            if !reg.mutations.contains_key(m) {
                err(&realm.source, format!("{what} lists unknown deviation mutation `{m}`"));
            }
        }
    }
    let realm_ref = |id: &Option<String>| id.as_ref().is_none_or(|r| reg.realms.contains_key(r));

    for method in reg.methods.values() {
        if !reg.realms.contains_key(&method.max_realm) {
            err(&method.source, format!("cultivation method `{}` has unknown max_realm `{}`", method.id, method.max_realm));
        }
        // Meditation must be able to fill qi, or a meditation session could never finish.
        for realm in reg.realms.values() {
            if realm.max_qi > 0 && realm.qi_per_meditation + method.qi_bonus <= 0 {
                err(
                    &method.source,
                    format!("cultivation method `{}` leaves realm `{}` with no qi gain from meditation", method.id, realm.id),
                );
            }
        }
    }
    for t in reg.techniques.values() {
        let what = format!("technique `{}`", t.id);
        if !realm_ref(&t.min_realm) {
            err(&t.source, format!("{what} has unknown min_realm"));
        }
        if t.qi_cost < 0 || t.range < 1 {
            err(&t.source, format!("{what} needs qi_cost >= 0 and range >= 1"));
        }
        if let Some(dao) = &t.dao
            && !reg.daos.contains_key(dao)
        {
            err(&t.source, format!("{what} names unknown dao `{dao}`"));
        }
        match t.effect {
            TechniqueEffect::Strike | TechniqueEffect::Bolt if t.damage.is_none() => {
                err(&t.source, format!("{what} is an attack but has no `damage`"));
            }
            TechniqueEffect::Heal if t.heal <= 0 => err(&t.source, format!("{what} heals but has no positive `heal`")),
            _ => {}
        }
        let mut evo_ids = BTreeSet::new();
        for evo in &t.evolutions {
            if evo.id.trim().is_empty() || !evo_ids.insert(evo.id.as_str()) {
                err(&t.source, format!("{what} has empty or duplicate evolution id `{}`", evo.id));
            }
            if let Some(sp) = &evo.special
                && !matches!(sp.as_str(), "burn" | "freeze" | "pierce_armor" | "cleanse" | "knockback")
            {
                err(&t.source, format!("{what} evolution `{}` has unknown special `{sp}`", evo.id));
            }
        }
    }
    for c in reg.creatures.values() {
        let who = format!("creature `{}`", c.id);
        if !realm_ref(&c.realm) {
            err(&c.source, format!("{who} has unknown realm"));
        }
        if c.method.as_ref().is_some_and(|m| !reg.methods.contains_key(m)) {
            err(&c.source, format!("{who} has unknown cultivation method"));
        }
        for t in &c.techniques {
            if !reg.techniques.contains_key(t) {
                err(&c.source, format!("{who} knows unknown technique `{t}`"));
            }
        }
    }
    for i in reg.items.values() {
        if i.teaches_method.as_ref().is_some_and(|m| !reg.methods.contains_key(m)) {
            err(&i.source, format!("item `{}` teaches unknown cultivation method", i.id));
        }
        if i.teaches_technique.as_ref().is_some_and(|t| !reg.techniques.contains_key(t)) {
            err(&i.source, format!("item `{}` teaches unknown technique", i.id));
        }
        if i.grade.as_ref().is_some_and(|g| !reg.grades.contains_key(g)) {
            err(&i.source, format!("item `{}` has unknown grade", i.id));
        }
        if i.durability == Some(0) {
            err(&i.source, format!("item `{}` has durability 0; omit it for items that never wear", i.id));
        }
        if let Some(f) = &i.deploys_formation
            && !reg.formations.contains_key(f)
        {
            err(&i.source, format!("item `{}` deploys unknown formation `{f}`", i.id));
        }
        if let Some(h) = &i.plants_herb
            && !reg.items.contains_key(h)
        {
            err(&i.source, format!("item `{}` plants unknown herb `{h}`", i.id));
        }
        if let Some(p) = &i.deploys_puppet
            && !reg.creatures.contains_key(p)
        {
            err(&i.source, format!("item `{}` deploys unknown puppet `{p}`", i.id));
        }
        if let Some(t) = &i.talisman_technique
            && !reg.techniques.contains_key(t)
        {
            err(&i.source, format!("item `{}` casts unknown technique `{t}`", i.id));
        }
    }
    for r in reg.recipes.values() {
        if !reg.items.contains_key(&r.output) {
            err(&r.source, format!("recipe `{}` produces unknown item `{}`", r.id, r.output));
        }
        for inp in &r.inputs {
            if !reg.items.contains_key(&inp.item) || inp.count == 0 {
                err(&r.source, format!("recipe `{}` has invalid input `{}`", r.id, inp.item));
            }
        }
        if let Some(st) = &r.station
            && !reg.items.contains_key(st)
            && !reg.furniture.contains_key(st)
            && !reg.furniture.values().any(|f| f.station_tag.as_deref() == Some(st.as_str()))
        {
            err(&r.source, format!("recipe `{}` requires unknown station `{st}`", r.id));
        }
        if let Some(fout) = &r.furniture_output
            && !reg.furniture.contains_key(fout)
        {
            err(&r.source, format!("recipe `{}` names unknown furniture_output `{fout}`", r.id));
        }
        if let Some(fl) = &r.special_flame
            && !reg.items.contains_key(fl)
        {
            err(&r.source, format!("recipe `{}` names unknown flame `{fl}`", r.id));
        }
        if !realm_ref(&r.min_realm) {
            err(&r.source, format!("recipe `{}` names unknown min_realm", r.id));
        }
    }
    for enc in reg.enchantments.values() {
        if !reg.items.contains_key(&enc.catalyst) {
            err(&enc.source, format!("enchantment `{}` uses unknown catalyst `{}`", enc.id, enc.catalyst));
        }
    }
    for fac in reg.factions.values() {
        for other in fac.rivals.iter().chain(&fac.allies) {
            if other == &fac.id {
                err(&fac.source, format!("faction `{}` lists itself in rivals/allies", fac.id));
            } else if !reg.factions.contains_key(other) {
                err(&fac.source, format!("faction `{}` references unknown faction `{other}`", fac.id));
            }
        }
    }
    for w in reg.worlds.values() {
        if !reg.realms.contains_key(&w.max_realm) {
            err(&w.source, format!("world `{}` names unknown max_realm `{}`", w.id, w.max_realm));
        }
        if w.time_ratio == 0 {
            err(&w.source, format!("world `{}` must have time_ratio >= 1", w.id));
        }
        if w.qi_density_percent < 10 {
            err(&w.source, format!("world `{}` must have qi_density_percent >= 10", w.id));
        }
        for b in &w.biomes {
            if !reg.biomes.contains_key(b) {
                err(&w.source, format!("world `{}` names unknown biome `{b}`", w.id));
            }
        }
        for f in &w.factions {
            if !reg.factions.contains_key(f) {
                err(&w.source, format!("world `{}` names unknown faction `{f}`", w.id));
            }
        }
    }
    for o in reg.offices.values() {
        if !reg.realms.contains_key(&o.min_realm) {
            err(&o.source, format!("office `{}` names unknown min_realm `{}`", o.id, o.min_realm));
        }
    }
    for sa in reg.site_anchors.values() {
        if !reg.biomes.contains_key(&sa.biome_id) {
            err(&sa.source, format!("site anchor `{}` names unknown biome `{}`", sa.id, sa.biome_id));
        }
        if let Some(rb) = &sa.realm_biome
            && !reg.biomes.contains_key(rb)
        {
            err(&sa.source, format!("site anchor `{}` names unknown realm_biome `{rb}`", sa.id));
        }
        if !reg.factions.contains_key(&sa.faction) {
            err(&sa.source, format!("site anchor `{}` names unknown faction `{}`", sa.id, sa.faction));
        }
    }
    for sc in reg.scenarios.values() {
        let valid_species = matches!(
            sc.species.as_str(),
            "human" | "spirit_beast" | "sword_spirit" | "yin_ghost" | "plant_spirit" | "bronze_automaton" | "heart_demon"
        );
        if !valid_species {
            err(&sc.source, format!("scenario `{}` names unknown species `{}`", sc.id, sc.species));
        }
        if !sc.start_site_biome.is_empty() && !reg.biomes.contains_key(&sc.start_site_biome) {
            err(&sc.source, format!("scenario `{}` names unknown start_site_biome `{}`", sc.id, sc.start_site_biome));
        }
        if let Some(r) = &sc.realm
            && !reg.realms.contains_key(r)
        {
            err(&sc.source, format!("scenario `{}` names unknown realm `{r}`", sc.id));
        }
        if let Some(m) = &sc.method
            && !reg.methods.contains_key(m)
        {
            err(&sc.source, format!("scenario `{}` names unknown method `{m}`", sc.id));
        }
        for t in &sc.techniques {
            if !reg.techniques.contains_key(t) {
                err(&sc.source, format!("scenario `{}` names unknown technique `{t}`", sc.id));
            }
        }
        for it in sc.equipment.iter().chain(&sc.items) {
            if !reg.items.contains_key(it) {
                err(&sc.source, format!("scenario `{}` names unknown item `{it}`", sc.id));
            }
        }
        if let Some(comp) = &sc.starting_companion
            && !reg.creatures.contains_key(comp)
        {
            err(&sc.source, format!("scenario `{}` names unknown starting_companion `{comp}`", sc.id));
        }
        for fac in sc.reputation.keys() {
            if !reg.factions.contains_key(fac) {
                err(&sc.source, format!("scenario `{}` names unknown reputation faction `{fac}`", sc.id));
            }
        }
        if let Some(w) = &sc.start_world
            && !reg.worlds.contains_key(w)
        {
            err(&sc.source, format!("scenario `{}` names unknown start_world `{w}`", sc.id));
        }
        if let Some(o) = &sc.court_office
            && !reg.offices.contains_key(o)
        {
            err(&sc.source, format!("scenario `{}` names unknown court_office `{o}`", sc.id));
        }
    }
    for g in reg.grades.values() {
        if g.sub_grades.is_empty() {
            err(&g.source, format!("grade `{}` needs at least one sub-grade", g.id));
        }
        if g.wield_realm.as_ref().is_some_and(|r| !reg.realms.contains_key(r)) {
            err(&g.source, format!("grade `{}` has unknown wield_realm", g.id));
        }
    }
    if reg.qualities.values().filter(|q| q.standard).count() > 1 {
        err("<content>", "more than one quality is marked `standard = true`".to_string());
    }
    if let Some(rules) = &reg.auto_collect {
        if !rules.min_value_per_weight.is_finite() || rules.min_value_per_weight < 0.0 {
            err("<auto_collect>", "auto_collect.min_value_per_weight must be a finite, non-negative number".to_string());
        }
        if rules.min_quality.as_ref().is_some_and(|q| !reg.qualities.contains_key(q)) {
            err("<auto_collect>", "auto_collect.min_quality names an unknown quality".to_string());
        }
        for liquid in &rules.liquids {
            if !reg.materials.get(liquid).is_some_and(|m| m.liquid) {
                err("<auto_collect>", format!("auto_collect.liquids lists `{liquid}`, which is not a liquid material"));
            }
        }
    }
    if !reg.qualities.is_empty() && reg.qualities.values().all(|q| q.spawn_weight == 0) {
        err("<content>", "every quality has spawn_weight 0".to_string());
    }
    for m in reg.mutations.values() {
        for part in &m.adds_parts {
            if part.kind.trim().is_empty() {
                err(&m.source, format!("mutation `{}` adds a part with no kind", m.id));
            }
        }
    }
}

/// Portrait style and parts: palette size, ramp slots, grid shapes and characters, and that every
/// generated slot has an option for both sexes.
fn validate_portraits(reg: &ContentRegistry, err: &mut impl FnMut(&str, String)) {
    let Some(style) = &reg.portrait_style else {
        if let Some(part) = reg.portrait_parts.values().next() {
            err(&part.source, "portrait parts are defined but there is no [portrait_style]".to_string());
        }
        return;
    };
    let origin = style.source.as_str();
    let pal_len = style.palette.len();
    if !matches!(pal_len, 32 | 64) {
        err(origin, format!("portrait_style defines {pal_len} colors; exactly 32 or 64 are required"));
    }
    if style.size == 0 || style.size > 128 {
        err(origin, "portrait_style.size must be 1-128".to_string());
    }
    let mut slots: Vec<u8> = vec![style.outline, style.eye_white, style.lips];
    slots.extend(style.elder_hair.iter().copied());
    slots.extend(style.eye_colors.iter().copied());
    for ramp in style
        .skin_tones
        .iter()
        .chain(&style.hair_colors)
        .chain(&style.hair_secondary_colors)
        .chain(&style.cloth_colors)
        .chain(&style.trim_colors)
        .chain(&style.ornament_colors)
    {
        if !matches!(ramp.len(), 3 | 4) {
            err(origin, format!("portrait_style ramp has length {}; expected 3 or 4", ramp.len()));
        }
        slots.extend(ramp.iter().copied());
    }
    if slots.iter().any(|s| *s as usize >= pal_len) {
        err(origin, format!("portrait_style uses a palette slot outside 0-{}", pal_len.saturating_sub(1)));
    }
    if style.skin_tones.is_empty() || style.hair_colors.is_empty() || style.eye_colors.is_empty() || style.cloth_colors.is_empty() {
        err(origin, "portrait_style needs at least one skin tone, hair color, eye color and cloth color".to_string());
    }

    let size = style.size as i32;
    for part in reg.portrait_parts.values() {
        let what = format!("portrait part `{}`", part.id);
        let rows = part.rows();
        if let Some(first) = rows.first() {
            let width = first.chars().count();
            if rows.iter().any(|r| r.chars().count() != width) {
                err(&part.source, format!("{what} has rows of different widths"));
            }
            if part.x < 0 || part.y < 0 || part.x + width as i32 > size || part.y + rows.len() as i32 > size {
                err(&part.source, format!("{what} does not fit the {size}x{size} canvas at ({}, {})", part.x, part.y));
            }
            for c in rows.iter().flat_map(|r| r.chars()) {
                if c != '.' && !PORTRAIT_ROLES.contains(c) && !part.legend.contains_key(&c) {
                    err(&part.source, format!("{what} uses `{c}`, which is neither a role letter nor in its legend"));
                    break;
                }
            }
        }
        for (c, slot) in &part.legend {
            if PORTRAIT_ROLES.contains(*c) || *c == '.' {
                err(&part.source, format!("{what} legend redefines reserved character `{c}`"));
            }
            if *slot as usize >= pal_len {
                err(&part.source, format!("{what} legend maps `{c}` outside the palette"));
            }
        }
        match (&part.mutation, part.slot) {
            (None, PortraitSlot::Overlay) => err(&part.source, format!("{what} is an overlay but names no `mutation`")),
            (Some(_), slot) if slot != PortraitSlot::Overlay => {
                err(&part.source, format!("{what} names a mutation but is not in the overlay slot"))
            }
            (Some(m), _) if !reg.mutations.contains_key(m) => err(&part.source, format!("{what} names unknown mutation `{m}`")),
            _ => {}
        }
    }
    for slot in PortraitSlot::GENERATED {
        for sex in [SexFilter::Male, SexFilter::Female] {
            let any = reg
                .portrait_parts
                .values()
                .any(|p| p.slot == slot && p.weight > 0 && p.min_age == 0 && (p.sex == SexFilter::Any || p.sex == sex));
            if !any {
                err(origin, format!("no portrait part for slot {slot:?} suits a young {sex:?} person"));
            }
        }
    }
}
