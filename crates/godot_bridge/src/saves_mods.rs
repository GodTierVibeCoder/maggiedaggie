use crate::{PreloadedMods, XianluSim, color, dict_roles, title_palette_and_roles, title_ui_slots};
use frontend::{Frontend, SpriteIndexLibrary, default_save_path};
use godot::prelude::*;
use sim_core::SaveGame;
use sim_core::content::REFERENCE_PALETTE;
use std::path::{Path, PathBuf};

impl XianluSim {
    pub(crate) fn ensure_preloaded(&mut self, mods_dir: &str) -> Result<&PreloadedMods, String> {
        let needs_load = self.preloaded.as_ref().is_none_or(|p| p.mods_dir != mods_dir);
        if needs_load {
            let path = Path::new(mods_dir);
            let (mut content, mod_report) =
                sim_core::content::load_mods_dir_or_embedded(path).map_err(|e| e.to_string())?;
            frontend::hydrate_external_portrait_pngs(path, &mut content);
            let sprites = match content.palettes.get(REFERENCE_PALETTE) {
                Some(reference) => SpriteIndexLibrary::load(path, &reference.colors),
                None => SpriteIndexLibrary::default(),
            };
            self.preloaded = Some(PreloadedMods {
                mods_dir: mods_dir.to_string(),
                content,
                mod_report,
                sprites,
            });
        }
        Ok(self.preloaded.as_ref().expect("preloaded just populated"))
    }

    pub(crate) fn resolved_save_path(&self, mods_str: &str) -> PathBuf {
        self.save_path_override
            .clone()
            .unwrap_or_else(|| default_save_path(Path::new(mods_str)))
    }

    pub(crate) fn saves_dir_for(&self, mods_str: &str) -> PathBuf {
        self.resolved_save_path(mods_str)
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map_or_else(|| PathBuf::from("saves"), PathBuf::from)
    }

    pub(crate) fn sanitize_slot_id(raw: &str) -> String {
        let mut s: String = raw
            .trim()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .take(48)
            .collect();
        if s.is_empty() {
            s = "quicksave".to_string();
        }
        s
    }

    pub(crate) fn next_copy_slot_id(dir: &Path) -> String {
        let now = frontend::game::now_unix_sec();
        for n in 1..=999 {
            let candidate = format!("copy_{now}_{n}");
            if !dir.join(format!("{candidate}.json")).exists() {
                return candidate;
            }
        }
        format!("copy_{now}_backup")
    }

    pub(crate) fn format_unix_ts(unix_sec: u64) -> String {
        if unix_sec == 0 {
            return "Unknown time".to_string();
        }
        let days = (unix_sec / 86400) as i64;
        let secs = unix_sec % 86400;
        let hour = secs / 3600;
        let minute = (secs % 3600) / 60;
        // Howard Hinnant civil-from-days (UTC)
        let z = days + 719468;
        let era = if z >= 0 { z } else { z - 146096 } / 146097;
        let doe = (z - era * 146097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = (yoe as i64) + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = y + if m <= 2 { 1 } else { 0 };
        format!("{year:04}-{m:02}-{d:02} {hour:02}:{minute:02} UTC")
    }

    pub(crate) fn collect_save_summaries(
        &mut self,
        mods_str: &str,
    ) -> Vec<(String, PathBuf, sim_core::save::SaveSummary, u64)> {
        let dir = self.saves_dir_for(mods_str);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return Vec::new();
        };
        let content_ref = self.preloaded.as_ref().map(|p| &p.content);
        let mut found = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if stem == "xianlu_backup" {
                continue;
            }
            let meta = std::fs::metadata(&path).ok();
            let mtime = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            let flen = meta.as_ref().map_or(0, |m| m.len());
            let sum = if let Some((cm, cl, cached)) = self.save_summary_cache.get(&path)
                && *cm == mtime
                && *cl == flen
            {
                cached.clone()
            } else if let Ok(save) = SaveGame::read_from(&path) {
                let s = save.summary_with_content(content_ref);
                self.save_summary_cache.insert(path.clone(), (mtime, flen, s.clone()));
                s
            } else {
                continue;
            };
            let ts = if sum.saved_unix_sec > 0 {
                sum.saved_unix_sec
            } else {
                mtime
            };
            found.push((stem.to_string(), path, sum, ts));
        }
        found.sort_by(|a, b| {
            let rank = |id: &str| match id {
                "quicksave" => 0_u8,
                "autosave" => 1_u8,
                _ => 2_u8,
            };
            rank(&a.0)
                .cmp(&rank(&b.0))
                .then_with(|| b.3.cmp(&a.3))
                .then_with(|| a.0.cmp(&b.0))
        });
        found
    }

    pub(crate) fn reload_mods_impl(&mut self, mods_dir: GString) -> Dictionary {
        let mut out = Dictionary::new();
        self.preloaded = None;
        let mods_str = mods_dir.to_string();
        match self.ensure_preloaded(&mods_str) {
            Ok(pre) => {
                let ids: Vec<&str> = pre.mod_report.loaded_mods.iter().map(|m| m.id.as_str()).collect();
                let count = ids.len() as i64;
                let err_count = pre.mod_report.errors.len() as i64;
                let msg = if err_count == 0 {
                    format!("Loaded {count} mod(s): {}", ids.join(", "))
                } else {
                    format!("Loaded {count} mod(s) with {err_count} warning(s): {}", ids.join(", "))
                };
                out.set("ok", true);
                out.set("mod_count", count);
                out.set("mod_errors", err_count);
                out.set("message", GString::from(msg.as_str()));
            }
            Err(e) => {
                out.set("ok", false);
                out.set("mod_count", 0_i64);
                out.set("mod_errors", 1_i64);
                out.set("message", GString::from(e.as_str()));
            }
        }
        out
    }

    pub(crate) fn install_user_mod_toml_impl(&mut self, mods_dir: GString, suggested_name: GString, toml_text: GString) -> Dictionary {
        let mut out = Dictionary::new();
        let mods_str = mods_dir.to_string();
        let sugg_str = suggested_name.to_string();
        let raw = toml_text.to_string();
        match sim_core::content::install_user_mod_toml_into_dir(Path::new(&mods_str), &sugg_str, &raw) {
            Ok((content, mod_report, mod_id)) => {
                let sprites = match content.palettes.get(REFERENCE_PALETTE) {
                    Some(reference) => SpriteIndexLibrary::load(Path::new(&mods_str), &reference.colors),
                    None => SpriteIndexLibrary::default(),
                };
                let count = mod_report.loaded_mods.len() as i64;
                let errs = mod_report.errors.len() as i64;
                self.preloaded = Some(PreloadedMods {
                    mods_dir: mods_str,
                    content,
                    mod_report,
                    sprites,
                });
                let msg = format!("Installed user mod '{mod_id}' ({count} mods active, {errs} errors).");
                out.set("ok", true);
                out.set("mod_id", GString::from(mod_id.as_str()));
                out.set("mod_count", count);
                out.set("message", GString::from(msg.as_str()));
            }
            Err(e) => {
                out.set("ok", false);
                out.set("mod_count", 0_i64);
                out.set("message", GString::from(e.as_str()));
            }
        }
        out
    }

    pub(crate) fn list_user_mods_summary_impl(&mut self, mods_dir: GString) -> GString {
        let mods_str = mods_dir.to_string();
        match self.ensure_preloaded(&mods_str) {
            Ok(pre) => {
                let names: Vec<String> = pre
                    .mod_report
                    .loaded_mods
                    .iter()
                    .map(|m| format!("{} v{}", m.id, m.version))
                    .collect();
                let s = format!(
                    "Active mods ({}, {} errs): {}",
                    names.len(),
                    pre.mod_report.errors.len(),
                    names.join(", ")
                );
                GString::from(s.as_str())
            }
            Err(e) => GString::from(e.as_str()),
        }
    }

    pub(crate) fn export_save_json_impl(&mut self, mods_dir: GString) -> GString {
        if let Some(fe) = self.fe.as_mut()
            && let Ok(json) = fe.game.export_save_json()
        {
            return GString::from(json.as_str());
        }
        let path = self.resolved_save_path(&mods_dir.to_string());
        if path.exists()
            && let Ok(raw) = std::fs::read_to_string(&path)
            && SaveGame::from_json(&raw).is_ok()
        {
            return GString::from(raw.as_str());
        }
        GString::new()
    }

    pub(crate) fn import_save_json_impl(&mut self, mods_dir: GString, json_text: GString) -> Dictionary {
        let mut out = Dictionary::new();
        let mods_str = mods_dir.to_string();
        if let Err(e) = self.ensure_preloaded(&mods_str) {
            out.set("ok", false);
            out.set("message", GString::from(e.as_str()));
            return out;
        }
        let save_path = self.resolved_save_path(&mods_str);
        let raw = json_text.to_string();
        if let Some(fe) = self.fe.as_mut() {
            fe.game.save_path = save_path;
            match fe.game.import_save_json(&raw) {
                Ok(msg) => {
                    self.territory_cache = None;
                    fe.reset_to_gameplay();
                    out.set("ok", true);
                    out.set("message", GString::from(msg.as_str()));
                }
                Err(e) => {
                    out.set("ok", false);
                    out.set("message", GString::from(e.as_str()));
                }
            }
            return out;
        }

        let pre = self.preloaded.as_ref().expect("preloaded");
        let mut save = match SaveGame::from_json(&raw) {
            Ok(s) => s,
            Err(e) => {
                out.set("ok", false);
                out.set("message", GString::from(format!("Invalid save JSON: {e}").as_str()));
                return out;
            }
        };
        save.locked = false;
        if let Err(e) = sim_core::Simulation::load(pre.content.clone(), &save) {
            out.set("ok", false);
            out.set("message", GString::from(format!("Incompatible save data: {e}").as_str()));
            return out;
        }
        if let Some(parent) = save_path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(e) = save.write_to(&save_path) {
            out.set("ok", false);
            out.set("message", GString::from(format!("Could not write quicksave: {e}").as_str()));
            return out;
        }
        let pname = save
            .entities
            .iter()
            .find(|e| e.player || e.commander_cursor)
            .and_then(|e| e.name.as_deref())
            .unwrap_or("Wanderer");
        let msg = format!("Imported {pname} · Turn {} · {} into quicksave slot.", save.ticks, save.zone_name);
        out.set("ok", true);
        out.set("message", GString::from(msg.as_str()));
        out
    }

    pub(crate) fn preload_mods_impl(&mut self, mods_dir: GString) -> GString {
        match self.ensure_preloaded(&mods_dir.to_string()) {
            Ok(_) => GString::new(),
            Err(e) => GString::from(e.as_str()),
        }
    }

    pub(crate) fn export_save_slot_json_impl(&mut self, mods_dir: GString, slot_id: GString) -> GString {
        let sid = slot_id.to_string();
        if sid.trim().is_empty() {
            return self.export_save_json(mods_dir);
        }
        let clean = Self::sanitize_slot_id(&sid);
        let path = self.saves_dir_for(&mods_dir.to_string()).join(format!("{clean}.json"));
        if path.exists()
            && let Ok(raw) = std::fs::read_to_string(&path)
            && SaveGame::from_json(&raw).is_ok()
        {
            return GString::from(raw.as_str());
        }
        GString::new()
    }

    pub(crate) fn list_saves_impl(&mut self, mods_dir: GString) -> Array<Dictionary> {
        let mods_str = mods_dir.to_string();
        let _ = self.ensure_preloaded(&mods_str);
        let slots = self.collect_save_summaries(&mods_str);
        let mut out = Array::new();
        for (slot_id, _path, sum, ts) in slots {
            let kind = match slot_id.as_str() {
                "quicksave" => "quicksave",
                "autosave" => "autosave",
                _ => "copy",
            };
            let default_label = match slot_id.as_str() {
                "quicksave" => "Quicksave (F2)".to_string(),
                "autosave" => "Autosave (Region Travel)".to_string(),
                _ => sum.character_name.clone(),
            };
            let label = if sum.slot_label.trim().is_empty() {
                default_label
            } else {
                sum.slot_label.clone()
            };
            let formatted_time = Self::format_unix_ts(ts);
            let summary_line = format!(
                "{} · {} · Day {} (Turn {}) · {}",
                sum.character_name, sum.realm, sum.day, sum.ticks, sum.zone_name
            );
            let mut d = Dictionary::new();
            d.set("slot_id", GString::from(slot_id.as_str()));
            d.set("kind", GString::from(kind));
            d.set("label", GString::from(label.as_str()));
            d.set("character_name", GString::from(sum.character_name.as_str()));
            d.set("realm", GString::from(sum.realm.as_str()));
            d.set("zone_name", GString::from(sum.zone_name.as_str()));
            d.set("ticks", sum.ticks as i64);
            d.set("day", sum.day as i64);
            d.set("seed", sum.seed as i64);
            d.set("game_version", GString::from(sum.game_version.as_str()));
            d.set("is_legacy", sum.is_legacy);
            d.set("locked", sum.locked && kind == "copy");
            d.set("saved_unix_sec", ts as i64);
            d.set("formatted_time", GString::from(formatted_time.as_str()));
            d.set("summary_line", GString::from(summary_line.as_str()));
            out.push(&d);
        }
        out
    }

    pub(crate) fn save_to_slot_impl(
        &mut self,
        mods_dir: GString,
        slot_id: GString,
        label: GString,
        locked: bool,
        allow_overwrite_locked: bool,
    ) -> Dictionary {
        let mut out = Dictionary::new();
        let mods_str = mods_dir.to_string();
        let dir = self.saves_dir_for(&mods_str);
        let _ = std::fs::create_dir_all(&dir);
        let raw_id = slot_id.to_string();
        let clean_id = if raw_id.trim().is_empty() || raw_id.trim() == "new_copy" {
            Self::next_copy_slot_id(&dir)
        } else {
            Self::sanitize_slot_id(&raw_id)
        };
        let target_path = dir.join(format!("{clean_id}.json"));
        let is_system_slot = clean_id == "quicksave" || clean_id == "autosave";
        if !is_system_slot && !allow_overwrite_locked && target_path.exists() {
            #[derive(serde::Deserialize)]
            struct LockPeek {
                #[serde(default)]
                locked: bool,
            }
            if let Ok(raw) = std::fs::read_to_string(&target_path)
                && serde_json::from_str::<LockPeek>(&raw).is_ok_and(|p| p.locked)
            {
                out.set("ok", false);
                out.set("slot_id", GString::from(clean_id.as_str()));
                out.set(
                    "message",
                    GString::from("Save slot is LOCKED (Protected). Unlock it first or create a new copy."),
                );
                return out;
            }
        }
        let Some(fe) = self.fe.as_mut() else {
            out.set("ok", false);
            out.set("message", GString::from("Start or load a run first before saving a new copy."));
            return out;
        };
        if fe.game.outcome == sim_core::AdvanceOutcome::PlayerDead {
            out.set("ok", false);
            out.set("message", GString::from("The dead cannot save."));
            return out;
        }
        let content_clone = fe.game.content.clone();
        let mut save = fe.game.stamped_save("", locked && !is_system_slot);
        let pname = save.summary_with_content(Some(&content_clone)).character_name;
        let lbl_trim = label.to_string().trim().to_string();
        save.slot_label = if !lbl_trim.is_empty() {
            lbl_trim
        } else if clean_id == "quicksave" {
            "Quicksave".to_string()
        } else if clean_id == "autosave" {
            "Autosave (Region Travel)".to_string()
        } else if save.locked {
            format!("{pname} (Protected Copy)")
        } else {
            format!("{pname} (Save Slot)")
        };
        match save.write_to(&target_path) {
            Ok(()) => {
                let tag = if save.locked { " [LOCKED]" } else { "" };
                let msg = format!("Saved '{}'{} ({}).", save.slot_label, tag, sim_core::save::GAME_VERSION_STR);
                out.set("ok", true);
                out.set("slot_id", GString::from(clean_id.as_str()));
                out.set("message", GString::from(msg.as_str()));
            }
            Err(e) => {
                out.set("ok", false);
                out.set("message", GString::from(format!("Could not write save: {e}").as_str()));
            }
        }
        out
    }

    pub(crate) fn duplicate_save_slot_impl(
        &mut self,
        mods_dir: GString,
        source_slot_id: GString,
        new_label: GString,
        locked: bool,
    ) -> Dictionary {
        let mut out = Dictionary::new();
        let mods_str = mods_dir.to_string();
        let dir = self.saves_dir_for(&mods_str);
        let _ = std::fs::create_dir_all(&dir);
        let src_id = Self::sanitize_slot_id(&source_slot_id.to_string());
        let src_path = dir.join(format!("{src_id}.json"));
        let Ok(mut save) = SaveGame::read_from(&src_path) else {
            out.set("ok", false);
            out.set("message", GString::from("Source save slot could not be read."));
            return out;
        };
        let _ = self.ensure_preloaded(&mods_str);
        let content_ref = self.preloaded.as_ref().map(|p| &p.content);
        let pname = save.summary_with_content(content_ref).character_name;
        let lbl_trim = new_label.to_string().trim().to_string();
        save.slot_label = if !lbl_trim.is_empty() {
            lbl_trim
        } else if locked {
            format!("{pname} (Protected Copy)")
        } else {
            format!("{pname} (Copy)")
        };
        save.locked = locked;
        save.saved_unix_sec = frontend::game::now_unix_sec();
        let new_id = Self::next_copy_slot_id(&dir);
        let dst_path = dir.join(format!("{new_id}.json"));
        match save.write_to(&dst_path) {
            Ok(()) => {
                let lock_note = if locked { "Protected [LOCKED] copy created" } else { "Save copy created" };
                let msg = format!("{lock_note}: '{}' ({})", save.slot_label, save.effective_game_version());
                out.set("ok", true);
                out.set("slot_id", GString::from(new_id.as_str()));
                out.set("message", GString::from(msg.as_str()));
            }
            Err(e) => {
                out.set("ok", false);
                out.set("message", GString::from(format!("Could not write copy: {e}").as_str()));
            }
        }
        out
    }

    pub(crate) fn set_save_slot_locked_impl(&mut self, mods_dir: GString, slot_id: GString, locked: bool) -> Dictionary {
        let mut out = Dictionary::new();
        let clean_id = Self::sanitize_slot_id(&slot_id.to_string());
        if clean_id == "quicksave" || clean_id == "autosave" {
            out.set("ok", false);
            out.set(
                "message",
                GString::from("System Quicksave & Autosave stay writable, click 'Copy & Lock' to make a protected backup copy!"),
            );
            return out;
        }
        let path = self.saves_dir_for(&mods_dir.to_string()).join(format!("{clean_id}.json"));
        let Ok(mut save) = SaveGame::read_from(&path) else {
            out.set("ok", false);
            out.set("message", GString::from("Save file not found or unreadable."));
            return out;
        };
        save.locked = locked;
        match save.write_to(&path) {
            Ok(()) => {
                let state = if locked { "LOCKED (Protected)" } else { "Unlocked" };
                out.set("ok", true);
                out.set("message", GString::from(format!("Slot '{}' is now {state}.", clean_id).as_str()));
            }
            Err(e) => {
                out.set("ok", false);
                out.set("message", GString::from(format!("Failed to update lock: {e}").as_str()));
            }
        }
        out
    }

    pub(crate) fn delete_save_slot_impl(&mut self, mods_dir: GString, slot_id: GString) -> Dictionary {
        let mut out = Dictionary::new();
        let clean_id = Self::sanitize_slot_id(&slot_id.to_string());
        let path = self.saves_dir_for(&mods_dir.to_string()).join(format!("{clean_id}.json"));
        if !path.exists() {
            out.set("ok", false);
            out.set("message", GString::from("Save file already removed."));
            return out;
        }
        if let Ok(save) = SaveGame::read_from(&path)
            && save.locked
        {
            out.set("ok", false);
            out.set("message", GString::from("This save copy is LOCKED. Unlock it first before deleting."));
            return out;
        }
        match std::fs::remove_file(&path) {
            Ok(()) => {
                out.set("ok", true);
                out.set("message", GString::from(format!("Deleted save slot '{clean_id}'.").as_str()));
            }
            Err(e) => {
                out.set("ok", false);
                out.set("message", GString::from(format!("Delete failed: {e}").as_str()));
            }
        }
        out
    }

    pub(crate) fn load_save_slot_impl(&mut self, mods_dir: GString, slot_id: GString, permadeath: bool) -> Dictionary {
        let mut out = Dictionary::new();
        let mods_str = mods_dir.to_string();
        if let Err(e) = self.ensure_preloaded(&mods_str) {
            out.set("ok", false);
            out.set("message", GString::from(e.as_str()));
            return out;
        }
        let dir = self.saves_dir_for(&mods_str);
        let clean_id = Self::sanitize_slot_id(&slot_id.to_string());
        let slot_path = dir.join(format!("{clean_id}.json"));
        let save = match SaveGame::read_from(&slot_path) {
            Ok(s) => s,
            Err(e) => {
                out.set("ok", false);
                out.set("message", GString::from(format!("Cannot load save: {e}").as_str()));
                return out;
            }
        };
        let pre = self.preloaded.as_ref().expect("preloaded");
        let sum = save.summary_with_content(Some(&pre.content));
        let quicksave_path = dir.join("quicksave.json");
        let load_note = if sum.is_legacy {
            format!(
                "Loaded {} (migrated {} -> {}).",
                sum.character_name,
                sum.game_version,
                sim_core::save::GAME_VERSION_STR
            )
        } else {
            format!("Loaded {} · Turn {} · {}.", sum.character_name, sum.ticks, sum.zone_name)
        };
        match Frontend::from_save(
            pre.content.clone(),
            pre.mod_report.clone(),
            pre.sprites.clone(),
            quicksave_path,
            &save,
            permadeath,
            Some(load_note.clone()),
        ) {
            Ok(mut fe) => {
                fe.ui.vi_keys = self.vi_keys_override;
                fe.set_touch_options(self.touch_mode_override, self.touch_tap_mode_override);
                fe.set_explore_stop_prefs(self.stop_explore_harvest_override, self.stop_explore_npc_override);
                fe.game.autosave_enabled = true;
                fe.game.sim.disable_replay_recording();
                self.territory_cache = None;
                self.fe = Some(fe);
                out.set("ok", true);
                out.set("migrated", sum.is_legacy);
                out.set("message", GString::from(load_note.as_str()));
            }
            Err(e) => {
                out.set("ok", false);
                out.set("message", GString::from(format!("Save load failed: {e}").as_str()));
            }
        }
        out
    }

    pub(crate) fn title_info_impl(&mut self, mods_dir: GString) -> Dictionary {
        let mut d = Dictionary::new();
        let mods_str = mods_dir.to_string();
        if self.ensure_preloaded(&mods_str).is_err() {
            return d;
        }
        let slots = self.collect_save_summaries(&mods_str);
        let pre = self.preloaded.as_ref().expect("loaded");
        if let Some((colors, roles, biome_name)) = title_palette_and_roles(&pre.content) {
            let pcols: Vec<Color> = colors.iter().map(|c| color(*c)).collect();
            d.set("palette", PackedColorArray::from(pcols.as_slice()));
            d.set("roles", dict_roles(roles));
            d.set("biome_name", GString::from(biome_name));
        }
        d.set("mod_count", pre.mod_report.loaded_mods.len() as i64);
        d.set("mod_errors", pre.mod_report.errors.len() as i64);

        let save_count = slots.len() as i64;
        let latest = slots
            .iter()
            .max_by_key(|(id, _, _, ts)| (*ts, u8::from(id == "quicksave")));
        let mut has_quicksave = false;
        let mut quicksave_summary = String::new();
        let mut latest_slot_id = String::new();
        if let Some((sid, _path, sum, _ts)) = latest {
            has_quicksave = true;
            latest_slot_id = sid.clone();
            let lock_tag = if sum.locked && sid != "quicksave" && sid != "autosave" {
                " [LOCKED]"
            } else {
                ""
            };
            quicksave_summary = format!(
                "{} · {} · Turn {} · {} [{}]{}",
                sum.character_name, sum.realm, sum.ticks, sum.zone_name, sum.game_version, lock_tag
            );
        }
        d.set("has_quicksave", has_quicksave);
        d.set("save_count", save_count);
        d.set("latest_slot_id", GString::from(latest_slot_id.as_str()));
        d.set("quicksave_summary", GString::from(quicksave_summary.as_str()));
        d
    }

    pub(crate) fn mod_report_preview_impl(&self) -> Dictionary {
        let mut d = Dictionary::new();
        let Some(pre) = self.preloaded.as_ref() else { return d };
        let (t, dm, h, dg) = title_ui_slots(Some(pre));
        let (text, dim, hi, danger) = (t as i64, dm as i64, h as i64, dg as i64);
        let r = &pre.mod_report;
        d.set("active", true);
        d.set(
            "title",
            GString::from(format!("Mod Load & Validation Report ({} loaded, {} error(s))", r.loaded_mods.len(), r.errors.len()).as_str()),
        );
        d.set("footer", GString::from("Esc or Close to return"));
        let mut lines = Array::new();
        let push_line = |lines: &mut Array<Dictionary>, txt: String, slot: i64| {
            let mut row = Dictionary::new();
            row.set("text", GString::from(txt.as_str()));
            row.set("slot", slot);
            lines.push(&row);
        };
        push_line(&mut lines, "Loaded Mods (in dependency order):".to_string(), hi);
        for m in &r.loaded_mods {
            let deps = if m.dependencies.is_empty() {
                String::new()
            } else {
                format!(" [requires: {}]", m.dependencies.join(", "))
            };
            let desc = if m.description.is_empty() { String::new() } else { format!(", {}", m.description) };
            push_line(&mut lines, format!("  {} v{} ({}){deps}{desc}", m.name, m.version, m.id), text);
        }
        if !r.quarantined_mods.is_empty() {
            push_line(&mut lines, String::new(), text);
            push_line(&mut lines, format!("Quarantined Mods: {}", r.quarantined_mods.join(", ")), danger);
        }
        push_line(&mut lines, String::new(), text);
        push_line(&mut lines, "Validation Errors:".to_string(), if r.errors.is_empty() { hi } else { danger });
        if r.errors.is_empty() {
            push_line(&mut lines, "  All mod files passed validation with 0 errors.".to_string(), text);
        } else {
            for e in &r.errors {
                push_line(&mut lines, format!("  {e}"), danger);
            }
        }
        if !r.overrides.is_empty() {
            push_line(&mut lines, String::new(), text);
            push_line(&mut lines, "Definition Overrides:".to_string(), hi);
            for o in r.overrides.iter().take(12) {
                push_line(&mut lines, format!("  {o}"), dim);
            }
        }
        d.set("lines", lines);
        d
    }

    pub(crate) fn controls_preview_impl(&self) -> Dictionary {
        let mut d = Dictionary::new();
        let (text, dim, hi, _) = title_ui_slots(self.preloaded.as_ref());
        let m = frontend::ui::build_controls_modal(hi, text, dim);
        d.set("active", true);
        d.set("title", GString::from(m.title.as_str()));
        d.set("footer", GString::from(m.footer.as_str()));
        let mut lines = Array::new();
        for (text, slot) in m.lines {
            let mut r = Dictionary::new();
            r.set("text", GString::from(text.as_str()));
            r.set("slot", slot as i64);
            lines.push(&r);
        }
        d.set("lines", lines);
        d
    }

    pub(crate) fn mod_manager_json_impl(&mut self, mods_dir: GString) -> GString {
        let mods_str = mods_dir.to_string();
        if !mods_str.is_empty()
            && self.ensure_preloaded(&mods_str).is_ok()
            && let Some(pre) = self.preloaded.as_ref()
        {
            return GString::from(
                frontend::ui::studios_phase5::format_mod_report_json(&pre.mod_report, &mods_str)
                    .as_str(),
            );
        }
        if let Some(fe) = self.fe.as_ref() {
            return GString::from(
                frontend::ui::studios_phase5::format_mod_report_json(
                    &fe.game.mod_report,
                    &mods_str,
                )
                .as_str(),
            );
        }
        GString::from(
            frontend::ui::studios_phase5::format_mod_report_json(&Default::default(), &mods_str)
                .as_str(),
        )
    }
}
