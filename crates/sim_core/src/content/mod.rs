//! Data-driven content definitions and the mod loader.

mod defs;
mod embedded_core {
    include!(concat!(env!("OUT_DIR"), "/embedded_core.rs"));
}
mod validate;

pub use defs::*;
use validate::{is_valid_id, validate};

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

/// A single problem found while loading content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentError {
    /// File (or virtual source) the problem originates from.
    pub origin: String,
    pub message: String,
}

impl ContentError {
    fn new(origin: impl Into<String>, message: impl Into<String>) -> Self {
        Self { origin: origin.into(), message: message.into() }
    }
}

impl fmt::Display for ContentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.origin, self.message)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ModManifest {
    pub id: String,
    pub name: String,
    #[serde(default = "default_mod_version")]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub dependencies: Vec<String>,
    #[serde(default)]
    pub load_after: Vec<String>,
}

fn default_mod_version() -> String {
    "0.1.0".to_string()
}

/// Summary produced when loading mods with quarantine / validation reporting.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModValidationReport {
    pub loaded_mods: Vec<ModManifest>,
    pub overrides: Vec<String>,
    pub quarantined_mods: Vec<String>,
    pub errors: Vec<ContentError>,
}

/// All discovered mod folders, resolved in topological dependency order.
struct DiscoveredMods {
    ordered: Vec<(ModManifest, std::path::PathBuf)>,
    quarantined: Vec<String>,
    errors: Vec<ContentError>,
}

fn discover_and_order_mods(root: &Path, embedded_core_preloaded: bool) -> Result<DiscoveredMods, ContentError> {
    let entries = std::fs::read_dir(root)
        .map_err(|e| ContentError::new(root.display().to_string(), format!("cannot read mods directory: {e}")))?;
    let mut mod_dirs: Vec<_> = entries
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .collect();
    mod_dirs.sort_by(|(a, _), (b, _)| (a != CORE_MOD, a).cmp(&(b != CORE_MOD, b)));

    let has_core = mod_dirs.iter().any(|(name, _)| name == CORE_MOD);
    let mut errors = Vec::new();
    let mut quarantined = Vec::new();
    if !has_core && !embedded_core_preloaded {
        errors.push(ContentError::new(
            root.display().to_string(),
            format!("the `{CORE_MOD}` mod folder is missing"),
        ));
    }

    let mut manifests_by_id: BTreeMap<String, (ModManifest, std::path::PathBuf, String)> = BTreeMap::new();
    for (folder, dir) in mod_dirs {
        if embedded_core_preloaded && folder == CORE_MOD {
            continue;
        }
        let mpath = dir.join("mod.toml");
        let origin = format!("mods/{folder}/mod.toml");
        let manifest = if mpath.is_file() {
            match std::fs::read_to_string(&mpath) {
                Ok(text) => match toml::from_str::<ModManifest>(&text) {
                    Ok(m) if !is_valid_id(&m.id) => {
                        errors.push(ContentError::new(&origin, format!("mod id `{}` is invalid: use lowercase letters, digits and `_` only", m.id)));
                        quarantined.push(folder);
                        continue;
                    }
                    Ok(m) => m,
                    Err(e) => {
                        errors.push(ContentError::new(&origin, e.to_string().trim_end()));
                        quarantined.push(folder);
                        continue;
                    }
                },
                Err(e) => {
                    errors.push(ContentError::new(&origin, format!("cannot read mod.toml: {e}")));
                    quarantined.push(folder);
                    continue;
                }
            }
        } else {
            ModManifest {
                id: folder.clone(),
                name: folder.clone(),
                version: "0.1.0".to_string(),
                author: String::new(),
                description: String::new(),
                dependencies: if folder != CORE_MOD && (has_core || embedded_core_preloaded) {
                    vec![CORE_MOD.to_string()]
                } else {
                    Vec::new()
                },
                load_after: Vec::new(),
            }
        };

        if let Some((_, _, first_origin)) = manifests_by_id.get(&manifest.id) {
            errors.push(ContentError::new(
                &origin,
                format!("duplicate mod id `{}` (already defined at {first_origin})", manifest.id),
            ));
            quarantined.push(manifest.id);
            continue;
        }
        manifests_by_id.insert(manifest.id.clone(), (manifest, dir, origin));
    }

    // Validate hard dependencies and drop mods with missing deps from the candidate graph.
    let all_ids: BTreeSet<String> = manifests_by_id.keys().cloned().collect();
    let mut valid_ids: BTreeSet<String> = BTreeSet::new();
    for (id, (m, _, origin)) in &manifests_by_id {
        let mut missing = Vec::new();
        for dep in &m.dependencies {
            let core_satisfied = embedded_core_preloaded && dep == CORE_MOD;
            if dep == id || (!all_ids.contains(dep) && !core_satisfied) {
                missing.push(dep.clone());
            }
        }
        if missing.is_empty() {
            valid_ids.insert(id.clone());
        } else {
            for dep in missing {
                errors.push(ContentError::new(origin, format!("mod `{id}` requires missing dependency `{dep}`")));
            }
            quarantined.push(id.clone());
        }
    }

    // Topological sort (Kahn): `core` first when ready, then alphabetical; edges from dependencies + present `load_after`.
    let mut in_deg: BTreeMap<String, usize> = BTreeMap::new();
    let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for id in &valid_ids {
        in_deg.insert(id.clone(), 0);
        edges.insert(id.clone(), BTreeSet::new());
    }
    for id in &valid_ids {
        let (m, _, _) = &manifests_by_id[id];
        let mut preds = BTreeSet::new();
        for dep in m.dependencies.iter().chain(&m.load_after) {
            if dep != id && valid_ids.contains(dep) {
                preds.insert(dep.clone());
            }
        }
        for p in preds {
            if edges.get_mut(&p).expect("valid").insert(id.clone()) {
                *in_deg.get_mut(id).expect("valid") += 1;
            }
        }
    }

    let mut ready: BTreeSet<(bool, String)> = in_deg
        .iter()
        .filter(|&(_, &deg)| deg == 0)
        .map(|(id, _)| (id != CORE_MOD, id.clone()))
        .collect();
    let mut ordered = Vec::new();
    let mut placed: BTreeSet<String> = BTreeSet::new();

    while let Some((_, id)) = ready.pop_first() {
        placed.insert(id.clone());
        let (m, path, _) = &manifests_by_id[&id];
        ordered.push((m.clone(), path.clone()));
        for succ in &edges[&id] {
            let deg = in_deg.get_mut(succ).expect("valid");
            *deg -= 1;
            if *deg == 0 {
                ready.insert((succ != CORE_MOD, succ.clone()));
            }
        }
    }

    let cyclic: Vec<String> = valid_ids.difference(&placed).cloned().collect();
    if !cyclic.is_empty() {
        errors.push(ContentError::new(
            root.display().to_string(),
            format!("dependency cycle involving mod(s): {}", cyclic.join(", ")),
        ));
        quarantined.extend(cyclic);
    }

    Ok(DiscoveredMods { ordered, quarantined, errors })
}

/// Every problem found while loading content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentErrors(pub Vec<ContentError>);

impl fmt::Display for ContentErrors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "failed to load mod content ({} problem(s)):", self.0.len())?;
        for e in &self.0 {
            writeln!(f, "  - {e}")?;
        }
        Ok(())
    }
}

impl std::error::Error for ContentErrors {}

trait ContentDef {
    const KIND: &'static str;
    fn id(&self) -> &str;
    fn source(&self) -> &str;
    fn set_source(&mut self, source: &str);
}

macro_rules! impl_content_def {
    ($ty:ty, $kind:literal) => {
        impl ContentDef for $ty {
            const KIND: &'static str = $kind;
            fn id(&self) -> &str {
                &self.id
            }
            fn source(&self) -> &str {
                &self.source
            }
            fn set_source(&mut self, source: &str) {
                self.source = source.to_string();
            }
        }
    };
}

impl_content_def!(ItemDef, "item");
impl_content_def!(CreatureDef, "creature");
impl_content_def!(MutationDef, "mutation");
impl_content_def!(MaterialDef, "material");
impl_content_def!(BiomeDef, "biome");
impl_content_def!(BodyPlanDef, "body plan");
impl_content_def!(NamePoolDef, "name pool");
impl_content_def!(PaletteDef, "palette");
impl_content_def!(RealmDef, "realm");
impl_content_def!(CultivationMethodDef, "cultivation method");
impl_content_def!(TechniqueDef, "technique");
impl_content_def!(GradeDef, "grade");
impl_content_def!(QualityDef, "quality");
impl_content_def!(PortraitPartDef, "portrait part");
impl_content_def!(DialogueDef, "dialogue");
impl_content_def!(TraitDef, "personality trait");
impl_content_def!(SpiritRootDef, "spirit root");
impl_content_def!(PhysiqueDef, "physique");
impl_content_def!(DaoDef, "dao");
impl_content_def!(RecipeDef, "recipe");
impl_content_def!(EnchantmentDef, "enchantment");
impl_content_def!(FormationDef, "formation");
impl_content_def!(FactionDef, "faction");
impl_content_def!(WorldDef, "world");
impl_content_def!(OfficeDef, "office");
impl_content_def!(SiteAnchorDef, "site anchor");
impl_content_def!(ScenarioDef, "scenario");
impl_content_def!(FurnitureDef, "furniture");

impl ContentRegistry {
    /// Realms from lowest to highest `order`.
    pub fn realm_ladder(&self) -> Vec<&RealmDef> {
        let mut ladder: Vec<&RealmDef> = self.realms.values().collect();
        ladder.sort_by_key(|r| (r.order, r.id.clone()));
        ladder
    }

    /// The starting (lowest) realm, if any realms are defined.
    pub fn lowest_realm(&self) -> Option<&RealmDef> {
        self.realm_ladder().into_iter().next()
    }

    /// The realm directly above `id`.
    pub fn next_realm(&self, id: &str) -> Option<&RealmDef> {
        let order = self.realms.get(id)?.order;
        self.realm_ladder().into_iter().find(|r| r.order > order)
    }

    /// An item's grade: its own, else the lowest-order grade.
    pub fn grade_of(&self, item: &ItemDef) -> Option<&GradeDef> {
        item.grade.as_ref().and_then(|g| self.grades.get(g)).or_else(|| self.grades.values().min_by_key(|g| g.order))
    }

    /// Quality used for items created without a roll.
    pub fn standard_quality(&self) -> Option<&QualityDef> {
        self.qualities.values().find(|q| q.standard).or_else(|| self.qualities.values().min_by_key(|q| q.order))
    }
}

/// Incrementally loads mod sources, then validates cross-references in [`finish`](Self::finish).
#[derive(Debug, Default)]
pub struct ContentLoader {
    registry: ContentRegistry,
    errors: Vec<ContentError>,
}

impl ContentLoader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse one TOML document. `origin` is used in error messages (usually a file path).
    pub fn add_source(&mut self, origin: &str, text: &str) {
        match toml::from_str::<ModFile>(text) {
            Ok(file) => self.merge(origin, file),
            Err(e) => self.errors.push(ContentError::new(origin, e.to_string().trim_end())),
        }
    }

    /// Load the compile-time embedded `core` mod directly from binary data.
    pub fn add_embedded_core(&mut self) {
        match toml::from_str::<ModManifest>(embedded_core::EMBEDDED_CORE_MOD_TOML) {
            Ok(manifest) => {
                for &(origin, text) in embedded_core::EMBEDDED_CORE_FILES {
                    self.add_source(origin, text);
                }
                self.registry.loaded_mods.push(manifest.id.clone());
                self.registry.manifests.push(manifest);
            }
            Err(e) => {
                self.errors
                    .push(ContentError::new("mods/core/mod.toml", e.to_string().trim_end()));
            }
        }
    }

    /// Load every mod folder under `root` (`core` first, then dependency-resolved order).
    pub fn add_mods_dir(&mut self, root: &Path) {
        let discovered = match discover_and_order_mods(root, false) {
            Ok(d) => d,
            Err(e) => {
                self.errors.push(e);
                return;
            }
        };
        self.errors.extend(discovered.errors);
        for (manifest, dir) in discovered.ordered {
            self.load_single_mod_dir(&manifest, &dir);
        }
    }

    fn load_single_mod_dir(&mut self, manifest: &ModManifest, dir: &Path) {
        let mut files: Vec<_> = match std::fs::read_dir(dir) {
            Ok(entries) => entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| {
                    p.is_file()
                        && p.extension().is_some_and(|ext| ext == "toml")
                        && p.file_name().is_none_or(|n| n != "mod.toml")
                })
                .collect(),
            Err(e) => {
                self.errors.push(ContentError::new(
                    dir.display().to_string(),
                    format!("cannot read mod folder: {e}"),
                ));
                return;
            }
        };
        files.sort();
        for file in files {
            let origin = format!("mods/{}/{}", manifest.id, file.file_name().unwrap_or_default().to_string_lossy());
            match std::fs::read_to_string(&file) {
                Ok(text) => self.add_source(&origin, &text),
                Err(e) => self.errors.push(ContentError::new(origin, format!("cannot read file: {e}"))),
            }
        }
        self.registry.loaded_mods.push(manifest.id.clone());
        self.registry.manifests.push(manifest.clone());
    }

    fn merge(&mut self, origin: &str, file: ModFile) {
        let reg: &mut ContentRegistryInner = &mut self.registry;
        insert_defs(&mut reg.items, file.item, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.creatures, file.creature, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.mutations, file.mutation, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.materials, file.material, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.biomes, file.biome, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.body_plans, file.body_plan, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.name_pools, file.name_pool, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.palettes, file.palette, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.realms, file.realm, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.methods, file.cultivation_method, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.techniques, file.technique, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.grades, file.grade, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.qualities, file.quality, origin, &mut reg.overrides, &mut self.errors);
        if let Some(rules) = file.auto_collect {
            if reg.auto_collect.is_some() {
                reg.overrides.push(format!("auto_collect rules overridden by {origin}"));
            }
            reg.auto_collect = Some(rules);
        }
        if let Some(rules) = file.rules {
            if reg.rules_source.is_some() {
                reg.overrides.push(format!("rules overridden by {origin}"));
            }
            reg.rules = rules;
            reg.rules_source = Some(origin.to_string());
        }
        if let Some(mut style) = file.portrait_style {
            if reg.portrait_style.is_some() {
                reg.overrides.push(format!("portrait_style overridden by {origin}"));
            }
            style.source = origin.to_string();
            reg.portrait_style = Some(style);
        }
        insert_defs(&mut reg.portrait_parts, file.portrait_part, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.dialogue, file.dialogue, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.traits, file.personality_trait, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.spirit_roots, file.spirit_root, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.physiques, file.physique, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.daos, file.dao, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.recipes, file.recipe, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.enchantments, file.enchantment, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.formations, file.formation, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.factions, file.faction, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.worlds, file.world, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.offices, file.office, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.site_anchors, file.site_anchor, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.scenarios, file.scenario, origin, &mut reg.overrides, &mut self.errors);
        insert_defs(&mut reg.furniture, file.furniture, origin, &mut reg.overrides, &mut self.errors);
    }

    /// Validate cross-references and invariants, returning the registry or every problem found.
    pub fn finish(mut self) -> Result<ContentRegistry, ContentErrors> {
        self.errors.extend(validate(&self.registry));
        if self.errors.is_empty() { Ok(self.registry) } else { Err(ContentErrors(self.errors)) }
    }
}

/// Convenience: load and validate every mod under `root`.
pub fn load_mods_dir(root: &Path) -> Result<ContentRegistry, ContentErrors> {
    let mut loader = ContentLoader::new();
    loader.add_mods_dir(root);
    loader.finish()
}

/// Load mods with quarantine recovery: if optional user mods contain broken TOML or invalid
/// references, keep `core` + valid mods loaded and return every error inside [`ModValidationReport`].
pub fn load_mods_dir_resilient(root: &Path) -> Result<(ContentRegistry, ModValidationReport), ContentErrors> {
    if let Ok(reg) = load_mods_dir(root) {
        let report = ModValidationReport {
            loaded_mods: reg.manifests.clone(),
            overrides: reg.overrides.clone(),
            quarantined_mods: Vec::new(),
            errors: Vec::new(),
        };
        return Ok((reg, report));
    }

    let discovered = discover_and_order_mods(root, false).map_err(|e| ContentErrors(vec![e]))?;
    let Some(core_idx) = discovered.ordered.iter().position(|(m, _)| m.id == CORE_MOD) else {
        return Err(ContentErrors(discovered.errors));
    };
    let core_entry = discovered.ordered[core_idx].clone();
    let user_ordered: Vec<_> = discovered
        .ordered
        .into_iter()
        .filter(|(m, _)| m.id != CORE_MOD)
        .collect();
    accept_mods_resilient(Some(core_entry), user_ordered, discovered.quarantined, discovered.errors)
}

/// Load the compile-time embedded `core` mod directly, usable in sandboxed Web/mobile/macOS targets.
pub fn load_embedded_core() -> Result<(ContentRegistry, ModValidationReport), ContentErrors> {
    let mut loader = ContentLoader::new();
    loader.add_embedded_core();
    let reg = loader.finish()?;
    let report = ModValidationReport {
        loaded_mods: reg.manifests.clone(),
        overrides: reg.overrides.clone(),
        quarantined_mods: Vec::new(),
        errors: Vec::new(),
    };
    Ok((reg, report))
}

/// Load `mods/` from disk when `mods/core/mod.toml` exists; otherwise fall back to the
/// compile-time embedded `core` mod and resiliently layer any external user mods found under `root`.
pub fn load_mods_dir_or_embedded(root: &Path) -> Result<(ContentRegistry, ModValidationReport), ContentErrors> {
    if !root.as_os_str().is_empty() && root.join(CORE_MOD).join("mod.toml").is_file() {
        return load_mods_dir_resilient(root);
    }
    if root.as_os_str().is_empty() || !root.is_dir() {
        return load_embedded_core();
    }
    let Ok(discovered) = discover_and_order_mods(root, true) else {
        return load_embedded_core();
    };
    accept_mods_resilient(None, discovered.ordered, discovered.quarantined, discovered.errors)
}

/// Validate and install a single `.toml` mod (manifest or content snippet) under `root`,
/// immediately testing it against the active mod stack (or embedded `core`).
/// On validation failure or quarantine, newly created files are rolled back cleanly.
pub fn install_user_mod_toml_into_dir(
    root: &Path,
    suggested_name: &str,
    toml_text: &str,
) -> Result<(ContentRegistry, ModValidationReport, String), String> {
    let trimmed = toml_text.trim();
    if trimmed.is_empty() {
        return Err("Mod TOML is empty.".to_string());
    }
    let parsed: toml::Value = toml::from_str(trimmed).map_err(|e| format!("Invalid TOML syntax: {e}"))?;
    let tbl = parsed.as_table().ok_or_else(|| "Mod TOML root must be a table.".to_string())?;

    let sanitize_id = |raw: &str| -> String {
        let mut out = String::new();
        let mut prev_underscore = false;
        for ch in raw.chars() {
            if ch.is_ascii_alphanumeric() {
                out.push(ch.to_ascii_lowercase());
                prev_underscore = false;
            } else if !prev_underscore && !out.is_empty() {
                out.push('_');
                prev_underscore = true;
            }
        }
        let cleaned = out.trim_matches('_').to_string();
        if cleaned.is_empty() || cleaned == CORE_MOD {
            if cleaned == CORE_MOD {
                "user_override".to_string()
            } else {
                "user_custom".to_string()
            }
        } else if cleaned.starts_with(|c: char| c.is_ascii_digit()) {
            format!("m_{cleaned}")
        } else {
            cleaned
        }
    };

    let stem = Path::new(suggested_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("user_custom");

    let is_manifest_only = tbl.contains_key("id") && tbl.contains_key("name") && !tbl.values().any(|v| v.is_array());
    let mod_id = if is_manifest_only {
        sanitize_id(tbl.get("id").and_then(|v| v.as_str()).unwrap_or(stem))
    } else {
        sanitize_id(stem)
    };

    let content_filename = if is_manifest_only {
        "mod.toml".to_string()
    } else if tbl.contains_key("item") {
        "items.toml".to_string()
    } else if tbl.contains_key("creature") {
        "creatures.toml".to_string()
    } else if tbl.contains_key("mutation") {
        "mutations.toml".to_string()
    } else if tbl.contains_key("recipe") {
        "recipes.toml".to_string()
    } else if tbl.contains_key("biome") {
        "biomes.toml".to_string()
    } else if tbl.contains_key("method") {
        "cultivation.toml".to_string()
    } else {
        let base_file = sanitize_id(stem);
        if base_file == "mod" { "content.toml".to_string() } else { format!("{base_file}.toml") }
    };

    let mod_dir = root.join(&mod_id);
    let mod_dir_existed = mod_dir.exists();
    std::fs::create_dir_all(&mod_dir).map_err(|e| format!("Could not create mod folder: {e}"))?;

    let manifest_path = mod_dir.join("mod.toml");
    let manifest_existed = manifest_path.exists();
    let target_path = mod_dir.join(&content_filename);
    let target_prev = std::fs::read_to_string(&target_path).ok();

    let rollback = || {
        if let Some(prev) = &target_prev {
            let _ = std::fs::write(&target_path, prev);
        } else {
            let _ = std::fs::remove_file(&target_path);
        }
        if !manifest_existed && !is_manifest_only {
            let _ = std::fs::remove_file(&manifest_path);
        }
        if !mod_dir_existed {
            let _ = std::fs::remove_dir_all(&mod_dir);
        }
    };

    if !manifest_existed && !is_manifest_only {
        let auto_manifest = format!(
            "id = \"{mod_id}\"\nname = \"User Mod ({mod_id})\"\nversion = \"0.1.0\"\nauthor = \"Player\"\ndescription = \"Custom user mod installed in-game.\"\ndependencies = [\"core\"]\n"
        );
        if let Err(e) = std::fs::write(&manifest_path, auto_manifest) {
            rollback();
            return Err(format!("Could not write mod.toml: {e}"));
        }
    }
    if let Err(e) = std::fs::write(&target_path, trimmed) {
        rollback();
        return Err(format!("Could not write {content_filename}: {e}"));
    }

    match load_mods_dir_or_embedded(root) {
        Ok((reg, report)) => {
            if report.quarantined_mods.iter().any(|q| q == &mod_id) {
                let err_detail = report
                    .errors
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ");
                rollback();
                Err(if err_detail.is_empty() {
                    format!("Mod `{mod_id}` failed validation and was rolled back.")
                } else {
                    err_detail
                })
            } else {
                Ok((reg, report, mod_id))
            }
        }
        Err(errs) => {
            rollback();
            Err(errs.to_string())
        }
    }
}

fn accept_mods_resilient(
    core_dir_entry: Option<(ModManifest, std::path::PathBuf)>,
    user_mods: Vec<(ModManifest, std::path::PathBuf)>,
    quarantined_mods: Vec<String>,
    errors: Vec<ContentError>,
) -> Result<(ContentRegistry, ModValidationReport), ContentErrors> {
    let load_subset = |mods: &[(ModManifest, std::path::PathBuf)]| -> Result<ContentRegistry, ContentErrors> {
        let mut loader = ContentLoader::new();
        if let Some((cm, cp)) = &core_dir_entry {
            loader.load_single_mod_dir(cm, cp);
        } else {
            loader.add_embedded_core();
        }
        for (m, p) in mods {
            loader.load_single_mod_dir(m, p);
        }
        loader.finish()
    };

    let mut accepted: Vec<(ModManifest, std::path::PathBuf)> = Vec::new();
    let mut accepted_ids: BTreeSet<String> = BTreeSet::from([CORE_MOD.to_string()]);
    let mut current_reg = load_subset(&accepted)?;

    let mut report = ModValidationReport {
        quarantined_mods,
        errors,
        ..Default::default()
    };

    for (manifest, path) in user_mods {
        if let Some(missing) = manifest.dependencies.iter().find(|d| !accepted_ids.contains(*d)) {
            report.quarantined_mods.push(manifest.id.clone());
            report.errors.push(ContentError::new(
                format!("mods/{}/mod.toml", manifest.id),
                format!("skipped `{}` because dependency `{missing}` failed to load", manifest.id),
            ));
            continue;
        }
        let mut candidate = accepted.clone();
        candidate.push((manifest.clone(), path.clone()));
        match load_subset(&candidate) {
            Ok(next_reg) => {
                accepted.push((manifest.clone(), path));
                accepted_ids.insert(manifest.id);
                current_reg = next_reg;
            }
            Err(ContentErrors(errs)) => {
                report.quarantined_mods.push(manifest.id);
                report.errors.extend(errs);
            }
        }
    }

    report.loaded_mods = current_reg.manifests.clone();
    report.overrides = current_reg.overrides.clone();
    Ok((current_reg, report))
}

/// Convenience: load and validate in-memory sources `(origin, toml_text)`, e.g. for tests.
pub fn load_sources(sources: &[(&str, &str)]) -> Result<ContentRegistry, ContentErrors> {
    let mut loader = ContentLoader::new();
    for (origin, text) in sources {
        loader.add_source(origin, text);
    }
    loader.finish()
}

fn insert_defs<T: ContentDef>(
    map: &mut BTreeMap<String, T>,
    defs: Vec<T>,
    origin: &str,
    overrides: &mut Vec<String>,
    errors: &mut Vec<ContentError>,
) {
    let mut seen = BTreeSet::new();
    for mut def in defs {
        def.set_source(origin);
        let id = def.id().to_string();
        if !is_valid_id(&id) {
            errors.push(ContentError::new(
                origin,
                format!("{} id `{id}` is invalid: use lowercase letters, digits and `_` only", T::KIND),
            ));
            continue;
        }
        if !seen.insert(id.clone()) {
            errors.push(ContentError::new(origin, format!("{} `{id}` is defined twice in this file", T::KIND)));
            continue;
        }
        if let Some(previous) = map.insert(id.clone(), def) {
            overrides.push(format!("{} `{id}` from {} overridden by {origin}", T::KIND, previous.source()));
        }
    }
}
