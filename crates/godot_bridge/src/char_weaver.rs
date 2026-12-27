use crate::{HistoryWeaverPreview, XianluSim, dict_bool, dict_i64, dict_str};
use frontend::Frontend;
use godot::prelude::*;
use sim_core::components::Sex;
use sim_core::content::{PhysiqueKind, PortraitSlot, REFERENCE_PALETTE};
use sim_core::portrait::PortraitOverride;
use sim_core::rng::SimRng;
use sim_core::species::PlayableSpecies;
use sim_core::{CharacterSpec, GridPos, Tile, WorldConfig, character_backgrounds};

fn portrait_slot_label(slot: PortraitSlot) -> &'static str {
    match slot {
        PortraitSlot::Aura => "Qi Aura Backdrop",
        PortraitSlot::HairBack => "Back Hair",
        PortraitSlot::ShoulderProp => "Back & Shoulder Prop",
        PortraitSlot::Body => "Body & Shoulders",
        PortraitSlot::Neck => "Collar & Robes",
        PortraitSlot::RobeTrim => "Robe Trim & Sash",
        PortraitSlot::Ears => "Ears & Audio",
        PortraitSlot::Face => "Face Contour",
        PortraitSlot::FaceShade => "Cheekbone Shading",
        PortraitSlot::AgeLines => "Age & Laugh Lines",
        PortraitSlot::Blush => "Blush & Freckles",
        PortraitSlot::Scar => "Battle Scars",
        PortraitSlot::Mark => "Forehead Marks",
        PortraitSlot::Mouth => "Mouth",
        PortraitSlot::Nose => "Nose",
        PortraitSlot::Sclera => "Sclera & Catchlight",
        PortraitSlot::Eyes => "Irises (L/R)",
        PortraitSlot::Lashes => "Eyelashes",
        PortraitSlot::Brows => "Eyebrows",
        PortraitSlot::Beard => "Facial Hair",
        PortraitSlot::HairCrown => "Topknot & Crown",
        PortraitSlot::HairFront => "Front Hair",
        PortraitSlot::Headwear => "Headwear & Pins",
        PortraitSlot::FaceMask => "Face Mask & Veil",
        PortraitSlot::Overlay => "Overlay",
    }
}

fn humanize_part_id(id: &str) -> String {
    id.split('_')
        .filter(|s| !s.is_empty())
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_portrait_transforms_json(raw: &str) -> std::collections::BTreeMap<PortraitSlot, sim_core::components::PortraitTransform> {
    let mut map = std::collections::BTreeMap::new();
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "{}" {
        return map;
    }
    let Ok(serde_json::Value::Object(obj)) = serde_json::from_str::<serde_json::Value>(trimmed) else {
        return map;
    };
    for slot in PortraitSlot::GENERATED {
        if let Some(entry) = obj.get(slot.id_str()).and_then(|v| v.as_object()) {
            let dx = entry.get("dx").and_then(|v| v.as_i64()).unwrap_or(0).clamp(-6, 6) as i8;
            let dy = entry.get("dy").and_then(|v| v.as_i64()).unwrap_or(0).clamp(-6, 6) as i8;
            let flip_x = entry.get("flip_x").and_then(|v| v.as_bool()).unwrap_or(false);
            let tr = sim_core::components::PortraitTransform { dx, dy, flip_x };
            if !tr.is_identity() {
                map.insert(slot, tr);
            }
        }
    }
    map
}

fn transforms_to_json(map: &std::collections::BTreeMap<PortraitSlot, sim_core::components::PortraitTransform>) -> String {
    let mut obj = serde_json::Map::new();
    for (slot, tr) in map {
        if !tr.is_identity() {
            obj.insert(
                slot.id_str().to_string(),
                serde_json::json!({ "dx": tr.dx, "dy": tr.dy, "flip_x": tr.flip_x }),
            );
        }
    }
    serde_json::Value::Object(obj).to_string()
}

pub(crate) fn spec_from_dict(spec: &Dictionary) -> CharacterSpec {
    let name_s = dict_str(spec, "name");
    let sex_s = dict_str(spec, "sex");
    let sex = if sex_s.eq_ignore_ascii_case("female") {
        Some(Sex::Female)
    } else if sex_s.eq_ignore_ascii_case("male") {
        Some(Sex::Male)
    } else {
        None
    };
    let age_val = dict_i64(spec, "age", 0);
    let age = (age_val > 0).then_some(age_val as u32);
    let root_s = dict_str(spec, "spirit_root");
    let spirit_root = (!root_s.is_empty() && root_s != "random").then_some(root_s);
    let traits_csv = dict_str(spec, "traits");
    let traits: Vec<String> = traits_csv
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    let phys_s = dict_str(spec, "physique");
    let physique = if phys_s.is_empty() || phys_s == "random" {
        None
    } else {
        Some(phys_s)
    };
    let portrait_seed_val = dict_i64(spec, "portrait_seed", -1);
    let portrait_seed = (portrait_seed_val >= 0).then_some(portrait_seed_val as u64);
    let bg_s = dict_str(spec, "background");
    let background = (!bg_s.is_empty()).then_some(bg_s);
    let sp_s = dict_str(spec, "species");
    let species = (!sp_s.is_empty()).then_some(PlayableSpecies::from_id(&sp_s));
    let sc_s = dict_str(spec, "scenario");
    let scenario = (!sc_s.is_empty()).then_some(sc_s);
    let unbound_sandbox = dict_bool(spec, "unbound_sandbox", false);
    let tutorial = spec.get("tutorial").and_then(|v| v.try_to::<bool>().ok());

    let parts_csv = dict_str(spec, "portrait_parts");
    let slot_parts: Vec<String> = if parts_csv.trim().is_empty() {
        Vec::new()
    } else {
        parts_csv.split(',').map(|s| s.trim().to_string()).collect()
    };
    let color_opt = |key: &str| -> Option<u8> {
        let v = dict_i64(spec, key, -1);
        (v >= 0).then_some(v as u8)
    };
    let skin = color_opt("portrait_skin");
    let hair = color_opt("portrait_hair");
    let hair_sub = color_opt("portrait_hair_sub");
    let eyes = color_opt("portrait_eyes");
    let eyes_right = color_opt("portrait_eyes_right");
    let cloth = color_opt("portrait_cloth");
    let trim = color_opt("portrait_trim");
    let ornament = color_opt("portrait_ornament");
    let transforms = parse_portrait_transforms_json(&dict_str(spec, "portrait_transforms"));
    let portrait_override = if slot_parts.iter().all(|s| s.is_empty())
        && skin.is_none()
        && hair.is_none()
        && hair_sub.is_none()
        && eyes.is_none()
        && eyes_right.is_none()
        && cloth.is_none()
        && trim.is_none()
        && ornament.is_none()
        && transforms.is_empty()
    {
        None
    } else {
        Some(PortraitOverride {
            slot_parts,
            skin,
            hair,
            hair_sub,
            eyes,
            eyes_right,
            cloth,
            trim,
            ornament,
            transforms,
        })
    };

    let clan_s = dict_str(spec, "clan_name");
    let clan_name = (!clan_s.trim().is_empty()).then(|| clan_s.trim().to_string());
    let mut custom_family = Vec::new();
    if let Some(arr) = spec.get("custom_family").and_then(|v| v.try_to::<Array<Dictionary>>().ok()) {
        for item in arr.iter_shared() {
            let sex_m = if dict_str(&item, "sex").eq_ignore_ascii_case("male") {
                sim_core::components::Sex::Male
            } else {
                sim_core::components::Sex::Female
            };
            let sr = dict_str(&item, "spirit_root");
            let spirit_root_m = (!sr.trim().is_empty() && sr != "random").then(|| sr.trim().to_string());
            let pseed_val = dict_i64(&item, "portrait_seed", -1);
            let portrait_seed_m = (pseed_val >= 0).then_some(pseed_val as u64);
            custom_family.push(sim_core::CustomFamilyMemberSpec {
                name: dict_str(&item, "name"),
                sex: sex_m,
                age: dict_i64(&item, "age", 20).clamp(12, 120) as u32,
                relation: sim_core::CustomFamilyRelation::from_id(&dict_str(&item, "relation")),
                spirit_root: spirit_root_m,
                obsessive: dict_bool(&item, "obsessive", false),
                placement: sim_core::FamilyStartPlacement::from_id(&dict_str(&item, "placement")),
                tier: sim_core::FamilyMemberTier::from_id(&dict_str(&item, "tier")),
                portrait_seed: portrait_seed_m,
                portrait_override: None,
            });
        }
    }

    let boons: Vec<String> = dict_str(spec, "boons")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    let flaws: Vec<String> = dict_str(spec, "flaws")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();

    let tut_ch = dict_i64(spec, "tutorial_chapter", 0);
    let tutorial_chapter = (1..=20).contains(&tut_ch).then_some(tut_ch as u8);
    let tutorial_safe_practice = spec.get("tutorial_safe_practice").and_then(|v| v.try_to::<bool>().ok());
    CharacterSpec {
        name: (!name_s.trim().is_empty()).then(|| name_s.trim().to_string()),
        sex,
        age,
        spirit_root,
        traits,
        physique,
        portrait_seed,
        background,
        species,
        scenario,
        portrait_override,
        persona_override: None,
        unbound_sandbox,
        tutorial,
        tutorial_chapter,
        tutorial_safe_practice,
        clan_name,
        custom_family,
        boons,
        flaws,
    }
}

fn parse_element(s: &str) -> sim_core::content::Element {
    use sim_core::content::Element;
    match s.trim().to_ascii_lowercase().as_str() {
        "fire" => Element::Fire,
        "earth" => Element::Earth,
        "metal" => Element::Metal,
        "water" => Element::Water,
        _ => Element::Wood,
    }
}

fn parse_custom_sects(spec: &Dictionary) -> Vec<sim_core::world_history::CustomSectSpec> {
    let mut out = Vec::new();
    if let Some(arr) = spec.get("custom_sects").and_then(|v| v.try_to::<Array<Dictionary>>().ok()) {
        for item in arr.iter_shared().take(8) {
            out.push(sim_core::world_history::CustomSectSpec {
                name: dict_str(&item, "name"),
                tradition: sim_core::world_history::CustomSectTradition::from_id(&dict_str(&item, "tradition")),
                element: parse_element(&dict_str(&item, "element")),
                emergence_year: dict_i64(&item, "emergence_year", 0).clamp(0, 1000) as u32,
                fate_policy: sim_core::world_history::CustomSectFatePolicy::from_id(&dict_str(&item, "fate_policy")),
            });
        }
    }
    out
}

fn parse_world_density(spec: &Dictionary) -> sim_core::worldgen::WorldGenDensity {
    sim_core::worldgen::WorldGenDensity {
        settlement_pct: dict_i64(spec, "settlement_density", 100).clamp(60, 220) as u16,
        liveliness_pct: dict_i64(spec, "liveliness_density", 100).clamp(60, 220) as u16,
        realms_pct: dict_i64(spec, "realms_density", 100).clamp(60, 220) as u16,
    }
}

impl XianluSim {
    pub(crate) fn character_options_impl(&self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(pre) = self.preloaded.as_ref() else { return d };
        let reg = &pre.content;

        let mut bgs = Array::new();
        for bg in character_backgrounds() {
            let mut item = Dictionary::new();
            item.set("id", GString::from(bg.id));
            item.set("name", GString::from(bg.name));
            item.set("role_tag", GString::from(bg.role_tag));
            item.set("description", GString::from(bg.description));
            let mut kit: Vec<String> = Vec::new();
            if let Some(w) = bg.replace_weapon {
                kit.push(reg.items.get(w).map_or_else(|| w.replace('_', " "), |d| d.name.clone()));
            }
            for a in bg.equip_armor {
                kit.push(reg.items.get(*a).map_or_else(|| a.replace('_', " "), |d| d.name.clone()));
            }
            for it in bg.items {
                kit.push(reg.items.get(*it).map_or_else(|| it.replace('_', " "), |d| d.name.clone()));
            }
            if bg.bonus_copper > 0 {
                kit.push(format!("+{}c", bg.bonus_copper));
            }
            item.set("gear_summary", GString::from(kit.join(", ").as_str()));
            let mut perks: Vec<String> = bg
                .starting_skills
                .iter()
                .map(|(sk, lv)| format!("{} Lv.{lv}", sk.name()))
                .collect();
            if let Some((fac, rep)) = bg.bonus_rep {
                let fname = reg
                    .factions
                    .get(fac)
                    .map(|f| f.name.clone())
                    .or_else(|| sim_core::non_human_world::enclave_template(fac).map(|e| e.name.to_string()))
                    .unwrap_or_else(|| fac.replace('_', " "));
                perks.push(format!("{fname} {rep:+}"));
            }
            item.set("skills_summary", GString::from(perks.join(" · ").as_str()));
            bgs.push(&item);
        }
        d.set("backgrounds", bgs);

        let mut roots: Vec<_> = reg.spirit_roots.values().collect();
        roots.sort_by_key(|r| (r.progress_percent, r.id.as_str()));
        let mut seen_root_names = std::collections::BTreeSet::new();
        let mut root_arr = Array::new();
        for r in roots {
            if !seen_root_names.insert(r.name.as_str()) {
                continue;
            }
            let r_cost = if r.progress_percent == 0 {
                -4
            } else if r.progress_percent <= 75 {
                -2
            } else if r.progress_percent <= 90 {
                -1
            } else if r.progress_percent <= 105 {
                0
            } else if r.progress_percent <= 135 {
                3
            } else if r.progress_percent <= 150 {
                5
            } else {
                7
            };
            let mut item = Dictionary::new();
            item.set("id", GString::from(r.id.as_str()));
            item.set("name", GString::from(r.name.as_str()));
            item.set("description", GString::from(r.description.as_str()));
            item.set("progress_percent", r.progress_percent as i64);
            item.set("destiny_cost", r_cost as i64);
            let elems: Vec<&str> = r.elements.iter().map(|e| e.label()).collect();
            item.set("elements", GString::from(elems.join(", ").as_str()));
            root_arr.push(&item);
        }
        d.set("spirit_roots", root_arr);

        let mut trait_arr = Array::new();
        for t in reg.traits.values() {
            let mut item = Dictionary::new();
            item.set("id", GString::from(t.id.as_str()));
            item.set("name", GString::from(t.name.as_str()));
            item.set("description", GString::from(t.description.as_str()));
            item.set("excludes", GString::from(t.excludes.join(",")));
            trait_arr.push(&item);
        }
        d.set("traits", trait_arr);

        let mut phys_arr = Array::new();
        for p in reg.physiques.values() {
            let mut item = Dictionary::new();
            item.set("id", GString::from(p.id.as_str()));
            item.set("name", GString::from(p.name.as_str()));
            let kind_str = match p.kind {
                PhysiqueKind::Physique => "physique",
                PhysiqueKind::Bloodline => "bloodline",
            };
            item.set("kind", GString::from(kind_str));
            item.set("badge", GString::from(p.badge.as_str()));
            item.set("description", GString::from(p.description.as_str()));
            item.set("destiny_cost", sim_core::scenarios::physique_cost(&p.id) as i64);
            phys_arr.push(&item);
        }
        d.set("physiques", phys_arr);

        let mut scen_arr = Array::new();
        for sc in sim_core::scenarios::sorted_scenarios(reg) {
            let mut item = Dictionary::new();
            item.set("id", GString::from(sc.id.as_str()));
            item.set("name", GString::from(sc.name.as_str()));
            item.set("difficulty", GString::from(sc.difficulty.as_str()));
            item.set("description", GString::from(sc.description.as_str()));
            item.set("destiny_points", sc.destiny_points as i64);
            item.set("species", GString::from(sc.species.as_str()));
            item.set(
                "locked_species",
                GString::from(if sc.locked_species { sc.species.as_str() } else { "" }),
            );
            item.set("locked_spirit_root", GString::from(sc.spirit_root.as_deref().unwrap_or("")));
            let cat = if sc.species != "human" {
                "weird"
            } else if matches!(
                sc.id.as_str(),
                "sect_outer_disciple"
                    | "bullied_sweeper_secret_ring"
                    | "favored_peak_youngest_disciple"
                    | "demonic_survival_pit_initiate"
                    | "undercover_rival_sect_mole"
                    | "jade_capital_censor_clerk"
                    | "golden_bell_novice_monk"
                    | "gaibang_street_urchin"
                    | "newly_ascended_court_envoy"
            ) {
                "sect"
            } else {
                "mortal"
            };
            item.set("category", GString::from(cat));
            item.set("tutorial", sc.tutorial_default);
            let sp_enum = sim_core::species::PlayableSpecies::from_id(&sc.species);
            item.set("species_label", GString::from(sp_enum.label()));
            let start_s = if let Some(tpl) = sim_core::non_human_world::enclave_by_species(sp_enum) {
                if sc.species != "human" && sc.species != "heart_demon" {
                    tpl.name.to_string()
                } else {
                    sc.start_site_biome.replace('_', " ")
                }
            } else if !sc.start_site_biome.is_empty() {
                sc.start_site_biome.replace('_', " ")
            } else {
                "Random Frontier".to_string()
            };
            item.set("start_summary", GString::from(start_s.as_str()));
            let mut sp_perks: Vec<String> = Vec::new();
            if sc.copper > 0 { sp_perks.push(format!("{}c", sc.copper)); }
            if sc.spirit_stones > 0 { sp_perks.push(format!("{} stones", sc.spirit_stones)); }
            if let Some(m) = &sc.method { sp_perks.push(m.replace('_', " ")); }
            if sc.nemesis_grudge > 0 { sp_perks.push(format!("Hunted ({})", sc.nemesis_grudge)); }
            item.set("perks_summary", GString::from(sp_perks.join(" · ").as_str()));
            scen_arr.push(&item);
        }
        d.set("scenarios", scen_arr);

        let mut boon_arr = Array::new();
        for b in sim_core::destiny::all_boons() {
            let mut item = Dictionary::new();
            item.set("id", GString::from(b.id));
            item.set("name", GString::from(b.name));
            item.set("cost", b.cost as i64);
            item.set("category", GString::from(b.category));
            item.set("description", GString::from(b.description));
            item.set("excludes", GString::from(b.excludes.join(",")));
            boon_arr.push(&item);
        }
        d.set("boons", boon_arr);

        let mut flaw_arr = Array::new();
        for f in sim_core::destiny::all_flaws() {
            let mut item = Dictionary::new();
            item.set("id", GString::from(f.id));
            item.set("name", GString::from(f.name));
            item.set("cost", f.cost as i64);
            item.set("category", GString::from(f.category));
            item.set("description", GString::from(f.description));
            item.set("excludes", GString::from(f.excludes.join(",")));
            flaw_arr.push(&item);
        }
        d.set("flaws", flaw_arr);

        let mut tier_arr = Array::new();
        for t in sim_core::FamilyMemberTier::ALL {
            let mut item = Dictionary::new();
            item.set("id", GString::from(t.id()));
            item.set("label", GString::from(t.label()));
            item.set("description", GString::from(t.description()));
            item.set("destiny_cost", t.destiny_cost() as i64);
            tier_arr.push(&item);
        }
        d.set("family_tiers", tier_arr);

        let mut trad_arr = Array::new();
        for tr in sim_core::world_history::CustomSectTradition::ALL {
            let mut item = Dictionary::new();
            item.set("id", GString::from(tr.id()));
            item.set("label", GString::from(tr.label()));
            trad_arr.push(&item);
        }
        d.set("sect_traditions", trad_arr);

        let mut sp_arr = Array::new();
        for sp in PlayableSpecies::ALL {
            let mut item = Dictionary::new();
            item.set("id", GString::from(sp.id()));
            item.set("name", GString::from(sp.label()));
            item.set("description", GString::from(sp.description()));
            sp_arr.push(&item);
        }
        d.set("species", sp_arr);

        let mut slots_arr = Array::new();
        for slot in PortraitSlot::GENERATED {
            let mut sdict = Dictionary::new();
            sdict.set("slot_id", GString::from(slot.id_str()));
            sdict.set("slot", GString::from(portrait_slot_label(slot)));
            sdict.set("tab_idx", slot.studio_tab() as i64);
            sdict.set("can_transform", slot.can_transform());
            let mut parts: Vec<_> = reg.portrait_parts.values().filter(|p| p.slot == slot).collect();
            parts.sort_by_key(|p| p.id.as_str());
            let mut parr = Array::new();
            let mut auto_p = Dictionary::new();
            auto_p.set("id", GString::from(""));
            auto_p.set("name", GString::from("(Auto)"));
            parr.push(&auto_p);
            for p in parts {
                let mut pd = Dictionary::new();
                pd.set("id", GString::from(p.id.as_str()));
                let disp = p.label.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| humanize_part_id(&p.id));
                pd.set("name", GString::from(disp.as_str()));
                parr.push(&pd);
            }
            sdict.set("parts", parr);
            slots_arr.push(&sdict);
        }
        d.set("portrait_slots", slots_arr);

        let mut presets_arr = Array::new();
        for pr in sim_core::portrait::portrait_archetype_presets() {
            let mut pd = Dictionary::new();
            pd.set("id", GString::from(pr.id));
            pd.set("label", GString::from(pr.label));
            pd.set("description", GString::from(pr.description));
            pd.set("skin", pr.skin as i64);
            pd.set("hair", pr.hair as i64);
            pd.set("hair_sub", pr.hair_sub as i64);
            pd.set("eyes", pr.eyes as i64);
            pd.set("eyes_right", pr.eyes_right.map_or(-1i64, |v| v as i64));
            pd.set("cloth", pr.cloth as i64);
            pd.set("trim", pr.trim as i64);
            pd.set("ornament", pr.ornament as i64);
            let mut pmap = Dictionary::new();
            for &(sk, pid) in pr.parts {
                pmap.set(sk, GString::from(pid));
            }
            pd.set("parts_map", pmap);
            presets_arr.push(&pd);
        }
        d.set("portrait_presets", presets_arr);

        let mut cc = Dictionary::new();
        let mut swatches = Dictionary::new();
        if let Some(style) = reg.portrait_style.as_ref() {
            cc.set("skin", style.skin_tones.len() as i64);
            cc.set("hair", style.hair_colors.len() as i64);
            cc.set("hair_sub", style.hair_secondary_colors.len() as i64);
            cc.set("eyes", style.eye_colors.len() as i64);
            cc.set("eyes_right", style.eye_colors.len() as i64);
            cc.set("cloth", style.cloth_colors.len() as i64);
            cc.set("trim", style.trim_colors.len() as i64);
            cc.set("ornament", style.ornament_colors.len() as i64);
            let slot_col = |idx: u8| {
                let c = style.palette.get(idx as usize).copied().unwrap_or(sim_core::content::Rgb8 { r: 200, g: 200, b: 200 });
                Color::from_rgba8(c.r, c.g, c.b, 255)
            };
            let first_idx = |r: &Vec<u8>| r.first().copied().unwrap_or(0);
            let skin_sw: Vec<Color> = style.skin_tones.iter().map(|r| slot_col(first_idx(r))).collect();
            let hair_sw: Vec<Color> = style.hair_colors.iter().map(|r| slot_col(first_idx(r))).collect();
            let hair_sub_sw: Vec<Color> = style.hair_secondary_colors.iter().map(|r| slot_col(first_idx(r))).collect();
            let eye_sw: Vec<Color> = style.eye_colors.iter().map(|&idx| slot_col(idx)).collect();
            let cloth_sw: Vec<Color> = style.cloth_colors.iter().map(|r| slot_col(first_idx(r))).collect();
            let trim_sw: Vec<Color> = style.trim_colors.iter().map(|r| slot_col(first_idx(r))).collect();
            let orn_sw: Vec<Color> = style.ornament_colors.iter().map(|r| slot_col(first_idx(r))).collect();
            swatches.set("skin", PackedColorArray::from(skin_sw.as_slice()));
            swatches.set("hair", PackedColorArray::from(hair_sw.as_slice()));
            swatches.set("hair_sub", PackedColorArray::from(hair_sub_sw.as_slice()));
            swatches.set("eyes", PackedColorArray::from(eye_sw.as_slice()));
            swatches.set("eyes_right", PackedColorArray::from(eye_sw.as_slice()));
            swatches.set("cloth", PackedColorArray::from(cloth_sw.as_slice()));
            swatches.set("trim", PackedColorArray::from(trim_sw.as_slice()));
            swatches.set("ornament", PackedColorArray::from(orn_sw.as_slice()));
        }
        d.set("color_counts", cc);
        d.set("color_swatches", swatches);
        let mut sizes_arr = Array::new();
        for cs in [
            sim_core::worldgen::ContinentSize::Compact,
            sim_core::worldgen::ContinentSize::Continental,
            sim_core::worldgen::ContinentSize::Grand,
            sim_core::worldgen::ContinentSize::Mythic,
        ] {
            let mut item = Dictionary::new();
            item.set("id", GString::from(cs.id()));
            item.set("label", GString::from(cs.label()));
            let (sw, sh) = cs.dimensions();
            item.set("width", sw as i64);
            item.set("height", sh as i64);
            sizes_arr.push(&item);
        }
        d.set("continent_sizes", sizes_arr);
        d
    }

    pub(crate) fn evaluate_character_spec_impl(&self, spec: Dictionary) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(pre) = self.preloaded.as_ref() else { return d };
        let reg = &pre.content;
        let cspec = spec_from_dict(&spec);
        let (spent, budget, breakdown) = sim_core::scenarios::compute_destiny_points(reg, &cspec);
        let over_budget = !cspec.unbound_sandbox && spent > budget;
        let (resolved_species, _) = sim_core::scenarios::resolve_species_and_template(reg, Some(&cspec));

        d.set("spent", spent as i64);
        d.set("budget", budget as i64);
        d.set("remaining", (budget - spent) as i64);
        d.set("over_budget", over_budget);
        d.set("species", GString::from(resolved_species.id()));
        let bd_str: Vec<String> = breakdown
            .iter()
            .map(|(k, v)| if *v >= 0 { format!("{k} +{v}") } else { format!("{k} {v}") })
            .collect();
        d.set("breakdown", GString::from(bd_str.join(", ").as_str()));

        let world_seed = dict_i64(&spec, "seed", 1).max(1) as u64;
        let portrait_seed = cspec.portrait_seed.unwrap_or(1);
        let sex = cspec.sex.unwrap_or(Sex::Male);
        let age = cspec.age.unwrap_or(19);
        if let Some((size, rgba)) = sim_core::portrait::preview_custom_rgba(
            reg,
            world_seed,
            portrait_seed,
            sex,
            age,
            cspec.physique.as_deref(),
            resolved_species,
            cspec.portrait_override.as_ref(),
        ) {
            d.set("size", size as i64);
            d.set("rgba", PackedByteArray::from(rgba.as_slice()));
        }
        let base_stats = sim_core::persona_stats::generate_persona_stats(
            world_seed,
            sim_core::components::StableId(1),
            &cspec.traits,
            cspec.physique.as_deref(),
            resolved_species,
        );
        let mut pstats = sim_core::persona_stats::apply_character_override(
            base_stats,
            cspec.persona_override.as_ref(),
            cspec.unbound_sandbox,
        );
        sim_core::destiny::preview_persona_modifiers(
            &mut pstats,
            cspec.spirit_root.as_deref(),
            &cspec.boons,
            &cspec.flaws,
        );
        let beauty_lock = if cspec.unbound_sandbox { "Sandbox" } else { "Locked Early" };
        let pline = format!(
            "Beauty {:+} ({}) · Pres {} · Wit {} · Con {} · Will {} · Fort {} · San {}",
            pstats.beauty, beauty_lock, pstats.presence, pstats.wit,
            pstats.constitution, pstats.willpower, pstats.fortune, pstats.sanity
        );
        d.set("persona_line", GString::from(pline.as_str()));
        d.set("beauty", pstats.beauty as i64);
        d.set("presence", pstats.presence as i64);
        d.set("wit", pstats.wit as i64);
        d.set("constitution", pstats.constitution as i64);
        d.set("willpower", pstats.willpower as i64);
        d.set("fortune", pstats.fortune as i64);
        d.set("sanity", pstats.sanity as i64);
        let phys_def = cspec.physique.as_deref().and_then(|id| reg.physiques.get(id));
        let max_hp = 24 + phys_def.map_or(0, |p| p.modifiers.max_hp) + (pstats.constitution as i32 - 48) / 4;
        let qi_pct = phys_def.map_or(100, |p| p.qi_percent);
        let max_qi = (10 * qi_pct / 100).max(5);
        let lifespan = 75 + phys_def.map_or(0, |p| p.lifespan_bonus as i32);
        d.set("max_hp", max_hp.max(10) as i64);
        d.set("max_qi", max_qi as i64);
        d.set("lifespan", lifespan as i64);
        d.set(
            "rootless_unlock",
            cspec.spirit_root.as_deref() == Some("no_root")
                || cspec.flaws.iter().any(|f| f == "shattered_dantian_start"),
        );
        d
    }

    pub(crate) fn preview_character_actor_impl(&self, spec: Dictionary) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(pre) = self.preloaded.as_ref() else { return d };
        let reg = &pre.content;
        let cspec = spec_from_dict(&spec);
        let world_seed = dict_i64(&spec, "seed", 1).max(1) as u64;
        let portrait_seed = cspec.portrait_seed.unwrap_or(1);
        let sex = cspec.sex.unwrap_or(Sex::Male);
        let age = cspec.age.unwrap_or(19);
        let (resolved_species, template) = sim_core::scenarios::resolve_species_and_template(reg, Some(&cspec));
        let sprite_key = reg
            .creatures
            .get(template)
            .and_then(|c| c.sprite.as_deref())
            .unwrap_or(match resolved_species {
                PlayableSpecies::Human => "wanderer",
                PlayableSpecies::SpiritBeast => "player_yao_beast",
                PlayableSpecies::SwordSpirit => "player_sword_spirit",
                PlayableSpecies::YinGhost => "player_jiangshi",
                PlayableSpecies::PlantSpirit => "player_plant_spirit",
                PlayableSpecies::BronzeAutomaton => "player_automaton",
                PlayableSpecies::HeartDemon => "player_heart_demon",
            });
        let persona = sim_core::components::Persona { sex, age: age.max(1) };
        let portrait = sim_core::portrait::build_custom_portrait(
            reg,
            world_seed,
            portrait_seed,
            persona,
            resolved_species,
            cspec.portrait_override.as_ref(),
        );
        let mut tags = Vec::new();
        if let Some(p) = portrait {
            tags.push(format!("cloth_ramp_{}", p.cloth % 7));
            if resolved_species == PlayableSpecies::Human {
                tags.push(format!("skin_ramp_{}", p.skin % 4));
            }
        }
        if resolved_species != PlayableSpecies::SwordSpirit
            && (matches!(
                cspec.background.as_deref(),
                Some("fallen_clan" | "imperial_guard" | "wanderer" | "river_wanderer")
            ) || resolved_species == PlayableSpecies::Human)
        {
            tags.push("eq_jian".to_string());
        }
        let Some((w, h, idx_rgba)) = pre.sprites.index_rgba(sprite_key, &tags) else {
            return d;
        };
        let Some(ref_pal) = reg.palettes.get(REFERENCE_PALETTE) else {
            return d;
        };
        let mut out_rgba = vec![0u8; (w * h * 4) as usize];
        for (i, ch) in idx_rgba.as_chunks::<4>().0.iter().enumerate() {
            if ch[3] == 0 {
                continue;
            }
            let slot = (ch[0] as usize).min(ref_pal.colors.len().saturating_sub(1));
            let c = ref_pal.colors[slot];
            let k = i * 4;
            out_rgba[k] = c.r;
            out_rgba[k + 1] = c.g;
            out_rgba[k + 2] = c.b;
            out_rgba[k + 3] = 255;
        }
        d.set("width", w as i64);
        d.set("height", h as i64);
        d.set("rgba", PackedByteArray::from(out_rgba.as_slice()));
        d
    }

    pub(crate) fn player_portrait_rgba_impl(&mut self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_mut() else { return d };
        let Some(p) = fe.game.sim.player() else { return d };
        let Some(img) = fe.game.sim.portrait_image(p) else { return d };
        let Some(style) = fe.game.sim.content().portrait_style.as_ref() else { return d };
        let rgba = img.to_rgba(&style.palette);
        d.set("size", img.size as i64);
        d.set("rgba", PackedByteArray::from(rgba.as_slice()));
        d
    }

    pub(crate) fn minimap_rgba_impl(&mut self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(fe) = self.fe.as_mut() else { return d };
        let views = fe.game.sim.entity_views();
        let sim = &mut fe.game.sim;
        let map = sim.tile_map();
        let (w, h) = (map.width(), map.height());
        let in_ow = sim.in_overworld_map();
        let ow_grid = in_ow.then(|| &sim.world_state().grid);
        let (x0, y0, rw, rh) = if in_ow {
            let ppos = views
                .iter()
                .find(|v| v.is_player && !v.dead)
                .map_or((w / 2, h / 2), |v| (v.pos.x, v.pos.y));
            let rw = w.clamp(1, 84);
            let rh = h.clamp(1, 46);
            let x0 = (ppos.0 - rw / 2).clamp(0, (w - rw).max(0));
            let y0 = (ppos.1 - rh / 2).clamp(0, (h - rh).max(0));
            (x0, y0, rw, rh)
        } else {
            (0, 0, w, h)
        };
        let mut rgba = vec![0u8; (rw * rh * 4) as usize];
        for ly in 0..rh {
            let y = y0 + ly;
            for lx in 0..rw {
                let x = x0 + lx;
                let pos = GridPos::new(x, y);
                let idx = ((ly * rw + lx) * 4) as usize;
                let c: [u8; 4] = if !sim.is_explored(pos) {
                    [10, 13, 20, 220]
                } else if let Some(grid) = ow_grid {
                    let pcol = grid.province_at(x, y).atlas_rgba();
                    match grid.get(x, y).tile_code() {
                        13 => [52, 128, 178, 255],
                        14 => [26, 78, 126, 255],
                        16 | 17 => [156, 170, 186, 255],
                        18 => [88, 224, 198, 255],
                        19 => [198, 168, 108, 255],
                        _ => pcol,
                    }
                } else {
                    match map.get(pos) {
                        Tile::Wall => [72, 82, 98, 255],
                        Tile::Window => [138, 178, 198, 255],
                        Tile::StairsDown => [212, 168, 72, 255],
                        Tile::StairsUp => [116, 212, 192, 255],
                        Tile::PavedRoad => [64, 68, 76, 255],
                        Tile::WoodFloor => [88, 62, 42, 255],
                        Tile::JadeFloor => [52, 108, 92, 255],
                        Tile::Bridge => [148, 114, 72, 255],
                        Tile::CanalWater => [44, 112, 134, 255],
                        Tile::SwiftRiver => [54, 146, 182, 255],
                        Tile::HotSpring => [112, 198, 192, 255],
                        Tile::BambooGrove => [34, 98, 62, 255],
                        Tile::TallGrass => [48, 118, 72, 255],
                        Tile::SpiritPaddy => [66, 148, 104, 255],
                        Tile::LotusPond => [38, 122, 128, 255],
                        Tile::CliffEdge => [24, 28, 38, 255],
                        Tile::DirtTrail => [114, 92, 64, 255],
                        Tile::TimberFence => [128, 92, 56, 255],
                        Tile::StoneSteps => [118, 126, 138, 255],
                        Tile::Floor => [28, 36, 48, 255],
                    }
                };
                rgba[idx..idx + 4].copy_from_slice(&c);
            }
        }
        // On Overworld, overlay discovered sites (including multi-tile footprints!) onto the regional crop.
        if in_ow {
            use sim_core::world_sim::SiteKind;
            for s in &sim.world_state().sites {
                if !s.discovered {
                    continue;
                }
                let col: [u8; 4] = if sim_core::regional_factions::is_custom_sect_faction(&s.faction) {
                    [88, 246, 212, 255]
                } else {
                    match s.kind {
                        SiteKind::ImperialCapital => [255, 222, 84, 255],
                        SiteKind::Sect => [118, 206, 252, 255],
                        SiteKind::Village | SiteKind::MarketTown => [242, 196, 112, 255],
                        SiteKind::BanditFortress | SiteKind::SecretRealm | SiteKind::Wilds => [236, 92, 96, 255],
                    }
                };
                for &(sx, sy) in std::iter::once(&(s.x, s.y)).chain(s.footprint.iter()) {
                    if !sim.is_explored(GridPos::new(sx, sy)) {
                        continue;
                    }
                    let lx = sx - x0;
                    let ly = sy - y0;
                    if lx >= 0 && lx < rw && ly >= 0 && ly < rh {
                        let idx = ((ly * rw + lx) * 4) as usize;
                        rgba[idx..idx + 4].copy_from_slice(&col);
                    }
                }
            }
        }
        for v in &views {
            if v.dead || v.is_player || !v.visible {
                continue;
            }
            let lx = v.pos.x - x0;
            let ly = v.pos.y - y0;
            if lx < 0 || lx >= rw || ly < 0 || ly >= rh {
                continue;
            }
            let marker: Option<([u8; 4], i32)> = if v.is_creature && v.hostile {
                Some(([224, 92, 84, 255], 0))
            } else if let Some(badge) = v.role_badge.as_deref() {
                match badge {
                    "merchant" | "herbalist" | "blacksmith" => Some(([255, 214, 64, 255], 1)),
                    "stall" => Some(([228, 168, 68, 255], 0)),
                    "broker" => Some(([204, 132, 255, 255], 1)),
                    "recruiter" | "mentor" => Some(([92, 232, 212, 255], 1)),
                    "nemesis" => Some(([255, 64, 96, 255], 1)),
                    "imperial" => Some(([248, 224, 148, 255], 0)),
                    _ => Some(([166, 162, 146, 255], 0)),
                }
            } else if v.is_creature {
                Some(([166, 162, 146, 255], 0))
            } else {
                None
            };
            if let Some((col, rad)) = marker {
                for dy in -rad..=rad {
                    for dx in -rad..=rad {
                        let px = lx + dx;
                        let py = ly + dy;
                        if px >= 0 && px < rw && py >= 0 && py < rh {
                            let idx = ((py * rw + px) * 4) as usize;
                            rgba[idx..idx + 4].copy_from_slice(&col);
                        }
                    }
                }
            }
        }
        if let Some(pv) = views.iter().find(|v| v.is_player && !v.dead) {
            let plx = pv.pos.x - x0;
            let ply = pv.pos.y - y0;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let px = plx + dx;
                    let py = ply + dy;
                    if px >= 0 && px < rw && py >= 0 && py < rh {
                        let idx = ((py * rw + px) * 4) as usize;
                        rgba[idx..idx + 4].copy_from_slice(&[127, 232, 240, 255]);
                    }
                }
            }
        }
        d.set("width", rw as i64);
        d.set("height", rh as i64);
        d.set("rgba", PackedByteArray::from(rgba.as_slice()));
        d
    }

    pub(crate) fn roll_random_name_impl(&self, seed: i64) -> GString {
        let Some(pre) = self.preloaded.as_ref() else { return GString::from("Lin Wei") };
        let Some(pool) = pre.content.name_pools.get("jianghu_person") else {
            return GString::from("Lin Wei");
        };
        let mut rng = SimRng::derive(seed as u64, 0x4E41_4D45);
        GString::from(sim_core::names::generate(pool, &mut rng).as_str())
    }

    pub(crate) fn preview_character_portrait_impl(&self, world_seed: i64, portrait_seed: i64, sex: GString, age: i32, physique: GString) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(pre) = self.preloaded.as_ref() else { return d };
        let sex_val = if sex.to_string().eq_ignore_ascii_case("female") { Sex::Female } else { Sex::Male };
        let phys_s = physique.to_string();
        let phys_opt = (!phys_s.is_empty() && phys_s != "none").then_some(phys_s.as_str());
        if let Some((size, rgba)) = sim_core::portrait::preview_rgba(
            &pre.content,
            world_seed as u64,
            portrait_seed as u64,
            sex_val,
            age.max(1) as u32,
            phys_opt,
        ) {
            d.set("size", size as i64);
            d.set("rgba", PackedByteArray::from(rgba.as_slice()));
        }
        d
    }

    pub(crate) fn start_custom_game_impl(&mut self, mods_dir: GString, spec: Dictionary) -> GString {
        let mods_str = mods_dir.to_string();
        if let Err(e) = self.ensure_preloaded(&mods_str) {
            return GString::from(e.as_str());
        }
        let pre = self.preloaded.as_ref().expect("preloaded");

        let seed = dict_i64(&spec, "seed", 1) as u64;
        let biome_s = dict_str(&spec, "biome");
        let biome = (!biome_s.is_empty()).then_some(biome_s);
        let permadeath = dict_bool(&spec, "permadeath", false);
        let sect_mode = dict_bool(&spec, "sect_mode", false);
        let sx = dict_i64(&spec, "sect_start_x", -1);
        let sy = dict_i64(&spec, "sect_start_y", -1);
        let sect_start_xy = if sect_mode && sx >= 0 && sy >= 0 {
            Some((sx as i32, sy as i32))
        } else {
            None
        };
        let load_quicksave = dict_bool(&spec, "load_quicksave", false);
        let continent_size = sim_core::worldgen::ContinentSize::from_id(&dict_str(&spec, "continent_size"));
        let history_years = dict_i64(&spec, "history_years", 400).clamp(0, 1000) as u32;
        let density = parse_world_density(&spec);
        let custom_sects = parse_custom_sects(&spec);

        let custom_char = if load_quicksave {
            None
        } else {
            let cspec = spec_from_dict(&spec);
            if !cspec.unbound_sandbox {
                let (spent, budget, _) = sim_core::scenarios::compute_destiny_points(&pre.content, &cspec);
                if spent > budget {
                    let msg = format!(
                        "Destiny points exceeded ({spent}/{budget}). Balance with Karmic Flaws or enable Unbound Sandbox."
                    );
                    return GString::from(msg.as_str());
                }
            }
            Some(cspec)
        };

        let config = WorldConfig {
            seed,
            biome,
            protagonist: "wanderer".to_string(),
            sect_mode,
            character: custom_char,
            continent_size,
            history_years,
            density,
            custom_sects,
            sect_start_xy,
        };
        let save_path = self.resolved_save_path(&mods_str);
        match Frontend::from_preloaded(
            pre.content.clone(),
            pre.mod_report.clone(),
            pre.sprites.clone(),
            save_path,
            config,
            permadeath,
            load_quicksave,
            false,
        ) {
            Ok(mut fe) => {
                fe.ui.vi_keys = self.vi_keys_override;
                fe.set_touch_options(self.touch_mode_override, self.touch_tap_mode_override);
                fe.set_explore_stop_prefs(self.stop_explore_harvest_override, self.stop_explore_npc_override);
                fe.game.autosave_enabled = true;
                fe.game.sim.disable_replay_recording();
                self.territory_cache = None;
                self.fe = Some(fe);
                GString::new()
            }
            Err(e) => GString::from(e.as_str()),
        }
    }

    /// Configure and start a session. Returns "" on success, or an error string.
    pub(crate) fn configure_impl(
        &mut self,
        mods_dir: GString,
        seed: i64,
        biome: GString,
        permadeath: bool,
        load_quicksave: bool,
        open_profile: bool,
    ) -> GString {
        let mods_str = mods_dir.to_string();
        if let Err(e) = self.ensure_preloaded(&mods_str) {
            return GString::from(e.as_str());
        }
        let pre = self.preloaded.as_ref().expect("preloaded");
        let biome_str = biome.to_string();
        let biome_override = (!biome_str.is_empty()).then_some(biome_str);
        let config = WorldConfig { seed: seed as u64, biome: biome_override, ..Default::default() };
        let save_path = self.resolved_save_path(&mods_str);
        match Frontend::from_preloaded(
            pre.content.clone(),
            pre.mod_report.clone(),
            pre.sprites.clone(),
            save_path,
            config,
            permadeath,
            load_quicksave,
            open_profile,
        ) {
            Ok(mut fe) => {
                fe.ui.vi_keys = self.vi_keys_override;
                fe.set_touch_options(self.touch_mode_override, self.touch_tap_mode_override);
                fe.set_explore_stop_prefs(self.stop_explore_harvest_override, self.stop_explore_npc_override);
                fe.game.autosave_enabled = true;
                fe.game.sim.disable_replay_recording();
                self.territory_cache = None;
                self.fe = Some(fe);
                GString::new()
            }
            Err(e) => GString::from(e.as_str()),
        }
    }
    pub(crate) fn roll_random_fate_spec_impl(&self, spec: Dictionary, seed: i64) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(pre) = self.preloaded.as_ref() else { return d };
        let base = spec_from_dict(&spec);
        let rolled = sim_core::destiny::roll_random_fate(&pre.content, seed.max(1) as u64, &base);
        d.set("spirit_root", GString::from(rolled.spirit_root.as_deref().unwrap_or("")));
        d.set("physique", GString::from(rolled.physique.as_deref().unwrap_or("none")));
        d.set("boons", GString::from(rolled.boons.join(",")));
        d.set("flaws", GString::from(rolled.flaws.join(",")));
        d
    }

    pub(crate) fn roll_full_random_spec_impl(&self, _spec: Dictionary, seed: i64) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(pre) = self.preloaded.as_ref() else { return d };
        let rolled = sim_core::destiny::roll_full_random_character(&pre.content, seed.max(1) as u64, false);
        d.set("scenario", GString::from(rolled.scenario.as_deref().unwrap_or("")));
        d.set("species", GString::from(rolled.species.unwrap_or(PlayableSpecies::Human).id()));
        d.set("name", GString::from(rolled.name.as_deref().unwrap_or("")));
        d.set("sex", GString::from(if rolled.sex == Some(Sex::Female) { "female" } else { "male" }));
        d.set("age", rolled.age.unwrap_or(19) as i64);
        d.set("background", GString::from(rolled.background.as_deref().unwrap_or("")));
        d.set("spirit_root", GString::from(rolled.spirit_root.as_deref().unwrap_or("")));
        d.set("physique", GString::from(rolled.physique.as_deref().unwrap_or("none")));
        d.set("portrait_seed", rolled.portrait_seed.unwrap_or(1) as i64);
        d.set("traits", GString::from(rolled.traits.join(",")));
        d.set("boons", GString::from(rolled.boons.join(",")));
        d.set("flaws", GString::from(rolled.flaws.join(",")));
        d.set("tutorial", rolled.tutorial.unwrap_or(false));
        d
    }

    pub(crate) fn roll_random_sect_name_impl(&self, seed: i64, tradition: GString) -> GString {
        let mut rng = SimRng::derive(seed.max(1) as u64, 0x5EC7_9A4E);
        let adj = [
            "Jade-Lotus", "Silver-Frost", "Cloud-Crane", "Crimson-Lotus", "Nine-Bell",
            "Silent-Bamboo", "Gilded-Peak", "Ashen-Tiger", "Mist-Willow", "Star-Shatter",
        ];
        let nouns = match sim_core::world_history::CustomSectTradition::from_id(&tradition.to_string()) {
            sim_core::world_history::CustomSectTradition::Monastic => ["Monastery", "Temple", "Pagoda", "Cloister", "Vihara"],
            sim_core::world_history::CustomSectTradition::Beggar => ["Alley-Union", "Bowl Society", "Wharf Band", "Knot Court", "Drifters"],
            sim_core::world_history::CustomSectTradition::Demonic => ["Stronghold", "Blood Hall", "Abyss Sect", "Fang Palace", "Grotto"],
            sim_core::world_history::CustomSectTradition::Orthodox => ["Sect", "Pavilion", "Sword Hall", "Peak", "Academy"],
        };
        let a = adj[rng.below(adj.len() as u32) as usize];
        let n = nouns[rng.below(nouns.len() as u32) as usize];
        GString::from(format!("{a} {n}").as_str())
    }

    pub(crate) fn weaver_configure_impl(&mut self, cfg: Dictionary) -> Dictionary {
        let Some(pre) = self.preloaded.as_ref() else { return Dictionary::new() };
        let wseed = dict_i64(&cfg, "seed", 42).max(1) as u64;
        let csize = sim_core::worldgen::ContinentSize::from_id(&dict_str(&cfg, "continent_size"));
        let tgt = dict_i64(&cfg, "target_years", 400).clamp(50, 1000) as u32;
        let density = parse_world_density(&cfg);
        let custom_sects = parse_custom_sects(&cfg);
        let (mut grid, mut sites) = sim_core::worldgen::generate_world_map_configured(
            wseed,
            "Willow Ford",
            sim_core::world_sim::SiteKind::Village,
            "willow_ford",
            "river_village",
            Some("misty_bamboo_forest".to_string()),
            &pre.content,
            csize,
            density,
        );
        let mut ledger = sim_core::world_history::WorldHistoryLedger::new(wseed, tgt);
        if !custom_sects.is_empty() {
            ledger.attach_custom_sects(&custom_sects, &pre.content, &mut grid, &mut sites, csize);
        }
        self.weaver = Some(HistoryWeaverPreview { seed: wseed, grid, sites, ledger });
        self.weaver_snapshot_dict()
    }

    pub(crate) fn weaver_reroll_selective_impl(&mut self, mode: GString, cfg: Dictionary) -> Dictionary {
        if self.weaver.is_none() {
            let _ = self.weaver_configure_impl(cfg.clone());
        }
        let Some(pre) = self.preloaded.as_ref() else { return Dictionary::new() };
        let m = mode.to_string();
        let csize = sim_core::worldgen::ContinentSize::from_id(&dict_str(&cfg, "continent_size"));
        let tgt = dict_i64(&cfg, "target_years", 400).clamp(50, 1000) as u32;
        let density = parse_world_density(&cfg);
        let custom_sects = parse_custom_sects(&cfg);
        if let Some(wv) = self.weaver.as_mut() {
            match m.as_str() {
                "terrain" => {
                    let next_seed = wv.seed.wrapping_add(9973).max(1);
                    let (mut grid, mut sites) = sim_core::worldgen::generate_world_map_configured(
                        next_seed,
                        "Willow Ford",
                        sim_core::world_sim::SiteKind::Village,
                        "willow_ford",
                        "river_village",
                        Some("misty_bamboo_forest".to_string()),
                        &pre.content,
                        csize,
                        density,
                    );
                    let mut ledger = sim_core::world_history::WorldHistoryLedger::new(next_seed, tgt);
                    if !custom_sects.is_empty() {
                        ledger.attach_custom_sects(&custom_sects, &pre.content, &mut grid, &mut sites, csize);
                    }
                    wv.seed = next_seed;
                    wv.grid = grid;
                    wv.sites = sites;
                    wv.ledger = ledger;
                }
                "factions" => {
                    let salt_seed = wv.seed.wrapping_add(31337).max(1);
                    let (_g, mut sites) = sim_core::worldgen::generate_world_map_configured(
                        salt_seed,
                        "Willow Ford",
                        sim_core::world_sim::SiteKind::Village,
                        "willow_ford",
                        "river_village",
                        Some("misty_bamboo_forest".to_string()),
                        &pre.content,
                        csize,
                        density,
                    );
                    let mut ledger = sim_core::world_history::WorldHistoryLedger::new(salt_seed, tgt);
                    if !custom_sects.is_empty() {
                        ledger.attach_custom_sects(&custom_sects, &pre.content, &mut wv.grid, &mut sites, csize);
                    }
                    wv.sites = sites;
                    wv.ledger = ledger;
                    wv.seed = salt_seed;
                }
                "history" => {
                    let hseed = wv.seed.wrapping_add(7919).max(1);
                    let mut ledger = sim_core::world_history::WorldHistoryLedger::new(hseed, tgt);
                    if !custom_sects.is_empty() {
                        ledger.attach_custom_sects(&custom_sects, &pre.content, &mut wv.grid, &mut wv.sites, csize);
                    }
                    ledger.step_years(&pre.content, &mut wv.grid, &mut wv.sites, tgt);
                    wv.ledger = ledger;
                }
                _ => {}
            }
        }
        self.weaver_snapshot_dict()
    }

    pub(crate) fn weaver_reset_impl(&mut self, seed: i64, continent_size: GString, target_years: i32) -> Dictionary {
        let Some(pre) = self.preloaded.as_ref() else { return Dictionary::new() };
        let wseed = seed.max(1) as u64;
        let csize = sim_core::worldgen::ContinentSize::from_id(&continent_size.to_string());
        let tgt = target_years.clamp(50, 1000) as u32;
        let (grid, sites) = sim_core::worldgen::generate_world_map_sized(
            wseed,
            "Willow Ford",
            sim_core::world_sim::SiteKind::Village,
            "willow_ford",
            "river_village",
            Some("misty_bamboo_forest".to_string()),
            &pre.content,
            csize,
        );
        let ledger = sim_core::world_history::WorldHistoryLedger::new(wseed, tgt);
        self.weaver = Some(HistoryWeaverPreview { seed: wseed, grid, sites, ledger });
        self.weaver_snapshot_dict()
    }

    pub(crate) fn weaver_step_impl(&mut self, delta_years: i32) -> Dictionary {
        let Some(pre) = self.preloaded.as_ref() else { return Dictionary::new() };
        if self.weaver.is_none() {
            return self.weaver_reset_impl(42, GString::from("continental"), 400);
        }
        if let Some(wv) = self.weaver.as_mut() {
            let rem = wv.ledger.target_years.saturating_sub(wv.ledger.current_year);
            let step = (delta_years.max(0) as u32).min(rem);
            if step > 0 {
                wv.ledger.step_years(&pre.content, &mut wv.grid, &mut wv.sites, step);
            }
        }
        self.weaver_snapshot_dict()
    }

    pub(crate) fn weaver_encyclopedia_impl(&self, category: i32) -> PackedStringArray {
        let mut out = PackedStringArray::new();
        let Some(wv) = self.weaver.as_ref() else { return out };
        if category == 5 {
            out.push(&format!(
                "Geography, Climate Provinces & Generated Settlements ({}x{} Continent, {} Sites):",
                wv.grid.width(),
                wv.grid.height(),
                wv.sites.len()
            ));
            for prov in sim_core::worldgen::ClimateProvince::ALL {
                let cnt = wv
                    .sites
                    .iter()
                    .filter(|s| wv.grid.province_at(s.x, s.y) == prov)
                    .count();
                out.push(&format!("  {}, {} site(s) · {}", prov.name(), cnt, prov.weather_hazard_note()));
            }
            out.push("");
            out.push("Discovered Settlements, Sects & Ruins:");
            let mut sorted_sites: Vec<&sim_core::world_sim::OverworldSite> = wv.sites.iter().collect();
            sorted_sites.sort_by_key(|s| (s.id, s.x, s.y));
            for s in sorted_sites.into_iter().take(24) {
                let prov = wv.grid.province_at(s.x, s.y);
                out.push(&format!(
                    "  [{},{}] {}, {:?} ({} · Faction: {})",
                    s.x,
                    s.y,
                    s.name,
                    s.kind,
                    prov.name(),
                    s.faction
                ));
            }
            return out;
        }
        for (line, _) in wv.ledger.encyclopedia_lines(category.max(0) as usize) {
            out.push(&line);
        }
        out
    }

    pub(crate) fn weaver_snapshot_dict(&self) -> Dictionary {
        use sim_core::worldgen::OverworldTerrain;
        use sim_core::world_sim::SiteKind;
        let mut d = Dictionary::new();
        let Some(wv) = self.weaver.as_ref() else { return d };
        let (w, h) = (wv.grid.width(), wv.grid.height());
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let t = wv.grid.get(x, y);
                let pcol = wv.grid.province_at(x, y).atlas_rgba();
                let col = match t {
                    OverworldTerrain::DeepWater => [24u8, 68, 114],
                    OverworldTerrain::River => [52, 124, 178],
                    OverworldTerrain::Road => [198, 168, 108],
                    OverworldTerrain::SpiritValley => [78, 218, 192],
                    OverworldTerrain::SnowPeaks => [226, 236, 246],
                    OverworldTerrain::HighPeaks => [146, 152, 162],
                    OverworldTerrain::Hills => [((pcol[0] as u16 + 116) / 2) as u8, ((pcol[1] as u16 + 112) / 2) as u8, ((pcol[2] as u16 + 96) / 2) as u8],
                    OverworldTerrain::BambooForest => [(pcol[0] as f32 * 0.65) as u8, ((pcol[1] as u16 + 128) / 2) as u8, (pcol[2] as f32 * 0.72) as u8],
                    OverworldTerrain::SpiritMarsh => [(pcol[0] as f32 * 0.72) as u8, ((pcol[1] as u16 + 98) / 2) as u8, ((pcol[2] as u16 + 124) / 2) as u8],
                    OverworldTerrain::Plains => [pcol[0], pcol[1], pcol[2]],
                };
                let k = ((y * w + x) * 4) as usize;
                rgba[k] = col[0];
                rgba[k + 1] = col[1];
                rgba[k + 2] = col[2];
                rgba[k + 3] = 255;
            }
        }
        let mut paint_sq = |mx: i32, my: i32, rad: i32, c: [u8; 3]| {
            for dy in -rad..=rad {
                for dx in -rad..=rad {
                    let (nx, ny) = (mx + dx, my + dy);
                    if (0..w).contains(&nx) && (0..h).contains(&ny) {
                        let k = ((ny * w + nx) * 4) as usize;
                        rgba[k] = c[0];
                        rgba[k + 1] = c[1];
                        rgba[k + 2] = c[2];
                        rgba[k + 3] = 255;
                    }
                }
            }
        };
        for s in &wv.sites {
            let tag = s.procedural_tag.as_deref().unwrap_or("");
            let c = if tag.starts_with("causal_ruin:") {
                [238, 68, 76]
            } else if tag.starts_with("custom_sect:") {
                [76, 238, 198]
            } else if tag.starts_with("sword_scar_canyon:") || tag.starts_with("thunder_crater:") {
                [216, 134, 255]
            } else if tag == "provincial_teleport_array" {
                [255, 224, 96]
            } else if sim_core::regional_factions::is_regional_minor_faction(&s.faction) {
                sim_core::regional_factions::faction_heraldic_rgb(&s.faction)
            } else {
                match s.kind {
                    SiteKind::Village | SiteKind::MarketTown => [244, 208, 120],
                    SiteKind::ImperialCapital => [255, 215, 64],
                    SiteKind::Sect => [116, 204, 248],
                    _ => [164, 224, 152],
                }
            };
            paint_sq(s.x, s.y, if tag.starts_with("causal_ruin:") || tag.starts_with("sword_scar") || tag.starts_with("custom_sect:") { 2 } else { 1 }, c);
            for &(fx, fy) in &s.footprint {
                paint_sq(fx, fy, 1, c);
            }
        }
        if let Some((px, py)) = self.weaver_sect_pick
            && (0..w).contains(&px)
            && (0..h).contains(&py)
        {
            for d in -4i32..=4 {
                if d.abs() >= 2 {
                    paint_sq(px + d, py, 0, [255, 232, 92]);
                    paint_sq(px, py + d, 0, [255, 232, 92]);
                }
            }
            paint_sq(px, py, 0, [255, 92, 92]);
        }

        let mut custom_status = Array::new();
        for cs in &wv.ledger.custom_sects {
            let mut sd = Dictionary::new();
            sd.set("name", GString::from(cs.spec.name.as_str()));
            sd.set("tradition", GString::from(cs.spec.tradition.label()));
            sd.set("element", GString::from(cs.spec.element.label()));
            sd.set("emergence_year", cs.spec.emergence_year as i64);
            sd.set("fate_policy", GString::from(cs.spec.fate_policy.label()));
            sd.set("status", GString::from(cs.status.as_str()));
            sd.set("fallen_ruin", cs.fallen_ruin);
            sd.set("tile_span", cs.tile_span as i64);
            custom_status.push(&sd);
        }

        let mut events = PackedStringArray::new();
        for (yr, ev) in wv.ledger.timeline.iter().rev().take(12) {
            events.push(&format!("[Yr {yr}] {ev}"));
        }
        d.set("seed", wv.seed as i64);
        d.set("current_year", wv.ledger.current_year as i64);
        d.set("target_years", wv.ledger.target_years as i64);
        d.set("era_name", GString::from(wv.ledger.active_era_name()));
        d.set("era_theme", GString::from(wv.ledger.active_era_theme()));
        d.set("width", w as i64);
        d.set("height", h as i64);
        d.set("rgba", PackedByteArray::from(rgba.as_slice()));
        d.set("recent_events", events);
        d.set("custom_sects_status", custom_status);
        d.set("sites_count", wv.sites.len() as i64);
        d.set("figures_count", wv.ledger.figures.len() as i64);
        d.set("conflicts_count", wv.ledger.conflicts.len() as i64);
        d.set("fallen_count", wv.ledger.fallen_sects.len() as i64);
        d.set("relics_count", wv.ledger.relics.len() as i64);
        d.set("finished", wv.ledger.current_year >= wv.ledger.target_years);
        d
    }

    pub(crate) fn weaver_set_sect_pick_impl(&mut self, tx: i32, ty: i32) -> Dictionary {
        use sim_core::worldgen::OverworldTerrain as T;
        let mut d = Dictionary::new();
        let Some(wv) = self.weaver.as_ref() else {
            d.set("ok", false);
            return d;
        };
        let (w, h) = (wv.grid.width(), wv.grid.height());
        if tx < 1 || ty < 1 || tx >= w - 1 || ty >= h - 1 {
            d.set("ok", false);
            d.set("walkable", false);
            return d;
        }
        let terrain = wv.grid.get(tx, ty);
        let walkable = terrain.walkable_on_foot();
        if walkable {
            self.weaver_sect_pick = Some((tx, ty));
        }
        let prov = wv.grid.province_at(tx, ty);
        let qi_label = match terrain {
            T::SpiritValley => "Abundant Spirit Vein (High)",
            T::BambooForest | T::Hills => "Steady Mountain Qi (Good)",
            T::SpiritMarsh => "Dense Yin/Herb Qi (Good)",
            _ => "Balanced Frontier Qi (Fair)",
        };
        let resources = match terrain {
            T::BambooForest => "Timber Rich · Herbs · Soil",
            T::Hills => "Stone & Ore Rich · Timber",
            T::SpiritValley => "Pure Qi · Jade Seam · Herbs",
            T::SpiritMarsh => "Herbs · Water · Timber",
            _ => "Flat Clearing · Road Access",
        };
        let nearest = wv
            .sites
            .iter()
            .min_by_key(|s| (s.x - tx).abs() + (s.y - ty).abs())
            .map(|s| format!("{} ({} tiles)", s.name, (s.x - tx).abs() + (s.y - ty).abs()))
            .unwrap_or_else(|| "Wilderness".to_string());
        d.set("ok", true);
        d.set("walkable", walkable);
        d.set("x", tx as i64);
        d.set("y", ty as i64);
        d.set("terrain", GString::from(terrain.label()));
        d.set("province", GString::from(prov.name()));
        d.set("qi_label", GString::from(qi_label));
        d.set("resources", GString::from(resources));
        d.set("nearest_site", GString::from(nearest.as_str()));
        d
    }

    pub(crate) fn encode_portrait_share_code_impl(&self, spec: Dictionary) -> GString {
        let Some(pre) = self.preloaded.as_ref() else { return GString::new() };
        let reg = &pre.content;
        let cspec = spec_from_dict(&spec);
        let world_seed = dict_i64(&spec, "seed", 1).max(1) as u64;
        let portrait_seed = cspec.portrait_seed.unwrap_or(1);
        let sex = cspec.sex.unwrap_or(Sex::Male);
        let age = cspec.age.unwrap_or(19);
        let (resolved_species, _) = sim_core::scenarios::resolve_species_and_template(reg, Some(&cspec));
        let persona = sim_core::components::Persona { sex, age: age.max(1) };
        let Some(p) = sim_core::portrait::build_custom_portrait(
            reg,
            world_seed,
            portrait_seed,
            persona,
            resolved_species,
            cspec.portrait_override.as_ref(),
        ) else {
            return GString::new();
        };
        let mut aligned = vec![String::new(); PortraitSlot::GENERATED.len()];
        for pid in &p.parts {
            if let Some(def) = reg.portrait_parts.get(pid)
                && let Some(idx) = PortraitSlot::GENERATED.iter().position(|&s| s == def.slot)
            {
                aligned[idx] = pid.clone();
            }
        }
        let ovr = PortraitOverride {
            slot_parts: aligned,
            skin: Some(p.skin),
            hair: Some(p.hair),
            hair_sub: p.hair_sub,
            eyes: Some(p.eyes),
            eyes_right: p.eyes_right,
            cloth: Some(p.cloth),
            trim: p.trim,
            ornament: p.ornament,
            transforms: p.transforms,
        };
        GString::from(sim_core::portrait::encode_portrait_share_code(&ovr).as_str())
    }

    pub(crate) fn decode_portrait_share_code_impl(&self, code: GString) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(pre) = self.preloaded.as_ref() else {
            d.set("ok", false);
            d.set("message", GString::from("Mods not loaded yet."));
            return d;
        };
        let reg = &pre.content;
        match sim_core::portrait::decode_portrait_share_code(&code.to_string()) {
            Ok(ovr) => {
                let mut aligned = vec![String::new(); PortraitSlot::GENERATED.len()];
                for (i, pid) in ovr.slot_parts.iter().enumerate() {
                    if pid.is_empty() {
                        continue;
                    }
                    if let Some(def) = reg.portrait_parts.get(pid)
                        && let Some(idx) = PortraitSlot::GENERATED.iter().position(|&s| s == def.slot)
                    {
                        aligned[idx] = pid.clone();
                    } else if ovr.slot_parts.len() == PortraitSlot::GENERATED.len() {
                        aligned[i] = pid.clone();
                    }
                }
                d.set("ok", true);
                d.set("portrait_parts", GString::from(aligned.join(",").as_str()));
                d.set("portrait_skin", ovr.skin.map_or(-1i64, |v| v as i64));
                d.set("portrait_hair", ovr.hair.map_or(-1i64, |v| v as i64));
                d.set("portrait_hair_sub", ovr.hair_sub.map_or(-1i64, |v| v as i64));
                d.set("portrait_eyes", ovr.eyes.map_or(-1i64, |v| v as i64));
                d.set("portrait_eyes_right", ovr.eyes_right.map_or(-1i64, |v| v as i64));
                d.set("portrait_cloth", ovr.cloth.map_or(-1i64, |v| v as i64));
                d.set("portrait_trim", ovr.trim.map_or(-1i64, |v| v as i64));
                d.set("portrait_ornament", ovr.ornament.map_or(-1i64, |v| v as i64));
                d.set("portrait_transforms", GString::from(transforms_to_json(&ovr.transforms).as_str()));
            }
            Err(err) => {
                d.set("ok", false);
                d.set("message", GString::from(err.as_str()));
            }
        }
        d
    }

    pub(crate) fn preview_family_member_portrait_impl(
        &self,
        world_seed: i64,
        member: Dictionary,
        clan_skin: i32,
        clan_hair: i32,
    ) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(pre) = self.preloaded.as_ref() else { return d };
        let reg = &pre.content;
        let Some(style) = reg.portrait_style.as_ref() else { return d };
        let sex = if dict_str(&member, "sex").eq_ignore_ascii_case("male") {
            Sex::Male
        } else {
            Sex::Female
        };
        let age = dict_i64(&member, "age", 20).clamp(12, 120) as u32;
        let rel = sim_core::CustomFamilyRelation::from_id(&dict_str(&member, "relation"));
        let blood_kin = matches!(
            rel,
            sim_core::CustomFamilyRelation::Parent
                | sim_core::CustomFamilyRelation::Sibling
                | sim_core::CustomFamilyRelation::Child
        );
        let name = dict_str(&member, "name");
        let pseed_raw = dict_i64(&member, "portrait_seed", -1);
        let pseed = if pseed_raw >= 0 {
            pseed_raw as u64
        } else {
            let mut h = world_seed.max(1) as u64 ^ 0xFA11_0001;
            for b in name.bytes() {
                h = h.wrapping_mul(1099511628211).wrapping_add(b as u64);
            }
            h
        };
        let ovr = if blood_kin && (clan_skin >= 0 || clan_hair >= 0) {
            Some(PortraitOverride {
                skin: (clan_skin >= 0).then_some(clan_skin as u8),
                hair: (clan_hair >= 0).then_some(clan_hair as u8),
                ..Default::default()
            })
        } else {
            None
        };
        let persona = sim_core::components::Persona { sex, age };
        let Some(p) = sim_core::portrait::build_custom_portrait(
            reg,
            world_seed.max(1) as u64,
            pseed,
            persona,
            PlayableSpecies::Human,
            ovr.as_ref(),
        ) else {
            return d;
        };
        if let Some(img) = sim_core::portrait::compose(reg, &p, Some(persona), &[]) {
            let rgba = img.to_rgba(&style.palette);
            d.set("size", img.size as i64);
            d.set("rgba", PackedByteArray::from(rgba.as_slice()));
        }
        d
    }

    pub(crate) fn vanity_mirror_json_impl(&mut self) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from(r#"{"ok":false,"message":"No active session."}"#);
        };
        let sim = &mut fe.game.sim;
        let Some(player) = sim.player() else {
            return GString::from(r#"{"ok":false,"message":"No active protagonist."}"#);
        };
        let world = sim.world();
        let reg = sim.content();
        let near = sim.can_use_vanity_mirror();
        let name = world.get::<sim_core::components::DisplayName>(player).map_or_else(|| "Wanderer".to_string(), |d| d.0.clone());
        let persona = world.get::<sim_core::components::Persona>(player).copied().unwrap_or(sim_core::components::Persona { sex: Sex::Male, age: 19 });
        let species = sim.non_human_state().map_or("human", |st| st.species.id()).to_string();
        let physique = world
            .get::<sim_core::components::InnatePhysiques>(player)
            .and_then(|p| p.0.first().cloned())
            .unwrap_or_default();
        let Some(portrait) = world.get::<sim_core::components::Portrait>(player) else {
            return GString::from(r#"{"ok":false,"message":"Your vessel has no portrait."}"#);
        };
        let mut aligned = vec![String::new(); PortraitSlot::GENERATED.len()];
        for pid in &portrait.parts {
            if let Some(def) = reg.portrait_parts.get(pid)
                && let Some(idx) = PortraitSlot::GENERATED.iter().position(|&s| s == def.slot)
            {
                aligned[idx] = pid.clone();
            }
        }
        let ovr = PortraitOverride {
            slot_parts: aligned.clone(),
            skin: Some(portrait.skin),
            hair: Some(portrait.hair),
            hair_sub: portrait.hair_sub,
            eyes: Some(portrait.eyes),
            eyes_right: portrait.eyes_right,
            cloth: Some(portrait.cloth),
            trim: portrait.trim,
            ornament: portrait.ornament,
            transforms: portrait.transforms.clone(),
        };
        let share_code = sim_core::portrait::encode_portrait_share_code(&ovr);
        let mut tr_obj = serde_json::Map::new();
        for (slot, tr) in &portrait.transforms {
            if !tr.is_identity() {
                tr_obj.insert(slot.id_str().to_string(), serde_json::json!({ "dx": tr.dx, "dy": tr.dy, "flip_x": tr.flip_x }));
            }
        }
        let out = serde_json::json!({
            "ok": true,
            "near_mirror": near,
            "name": name,
            "sex": if persona.sex == Sex::Female { "female" } else { "male" },
            "age": persona.age,
            "species": species,
            "physique": physique,
            "world_seed": fe.game.seed,
            "slot_parts": aligned,
            "skin": portrait.skin,
            "hair": portrait.hair,
            "hair_sub": portrait.hair_sub.map_or(-1i32, |v| v as i32),
            "eyes": portrait.eyes,
            "eyes_right": portrait.eyes_right.map_or(-1i32, |v| v as i32),
            "cloth": portrait.cloth,
            "trim": portrait.trim.map_or(-1i32, |v| v as i32),
            "ornament": portrait.ornament.map_or(-1i32, |v| v as i32),
            "transforms": serde_json::Value::Object(tr_obj),
            "share_code": share_code,
        })
        .to_string();
        GString::from(out.as_str())
    }

    pub(crate) fn apply_vanity_mirror_restyle_impl(&mut self, spec: Dictionary) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from(r#"{"ok":false,"message":"No active session."}"#);
        };
        if !fe.game.sim.can_use_vanity_mirror() {
            return GString::from(r#"{"ok":false,"message":"Stand near a Bronze Vanity Mirror to restyle your appearance."}"#);
        }
        let cspec = spec_from_dict(&spec);
        let ovr = cspec.portrait_override.unwrap_or_default();
        let out = match fe.game.sim.restyle_player_portrait(ovr) {
            Ok(msg) => {
                fe.game.revision += 1;
                fe.ui.revision = fe.ui.revision.saturating_add(1);
                serde_json::json!({ "ok": true, "message": msg })
            }
            Err(err) => serde_json::json!({ "ok": false, "message": err }),
        };
        GString::from(out.to_string().as_str())
    }

    pub(crate) fn character_profile_studio_json_impl(&mut self, skill_filter: GString, swap_slot_idx: i32) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from(r#"{"active":false}"#);
        };
        GString::from(fe.character_profile_studio_json(&skill_filter.to_string(), swap_slot_idx).as_str())
    }

    pub(crate) fn character_profile_studio_action_impl(&mut self, act: GString, arg_idx: i32, item_sid: i64) -> GString {
        let Some(fe) = self.fe.as_mut() else {
            return GString::from(r#"{"ok":false,"message":"No active session."}"#);
        };
        GString::from(
            fe.character_profile_studio_action(&act.to_string(), arg_idx, item_sid.max(0) as u64)
                .as_str(),
        )
    }

    pub(crate) fn character_profile_portrait_rgba_impl(&mut self) -> PackedByteArray {
        let Some(fe) = self.fe.as_mut() else {
            return PackedByteArray::new();
        };
        let bytes = fe.character_profile_portrait_rgba();
        PackedByteArray::from(bytes.as_slice())
    }
}
