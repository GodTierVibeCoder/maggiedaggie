//! Offline CC0 sample-based Wuxia music renderer for Xianlu.
//!
//! Reads CC0-1.0 Guzheng, Xiao, and Erhu samples from `art/music_samples/`,
//! sequences sparse pentatonic arrangements with gentle rubato, round-robin
//! variation, and a stereo mountain-hall reverb, folds decay tails seamlessly
//! across the loop seam, and writes compact `.ogg` loops to `mods/core/music/`
//! (plus optional `.wav` audition files).

use std::collections::BTreeMap;
use std::f32::consts::PI;
use std::fs::{self, File};
use std::io::BufWriter;
use std::num::{NonZeroU8, NonZeroU32};
use std::path::{Path, PathBuf};
use vorbis_rs::{VorbisBitrateManagementStrategy, VorbisEncoderBuilder};

const SAMPLE_RATE: u32 = 44_100;
const TAIL_SECS: f32 = 5.5;

#[derive(Clone, Copy)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    fn next_u32(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 32) as u32
    }

    fn bipolar(&mut self) -> f32 {
        ((self.next_u32() as f64) / (u32::MAX as f64) * 2.0 - 1.0) as f32
    }
}

#[derive(Clone)]
struct AudioClip {
    sample_rate: u32,
    l: Vec<f32>,
    r: Vec<f32>,
}

#[derive(Clone, Debug)]
struct RegionMeta {
    rel_path: String,
    group: String,
    pitch_keycenter: i32,
    lokey: i32,
    hikey: i32,
    tune_cents: f32,
    volume_db: f32,
}

struct LoadedRegion {
    meta: RegionMeta,
    clip: AudioClip,
}

struct SampleBank {
    regions: Vec<LoadedRegion>,
    rr_cursor: BTreeMap<i32, usize>,
}

impl SampleBank {
    fn pick_region(&mut self, target_midi: i32, group_filter: &str) -> Option<&LoadedRegion> {
        let mut best_dist = i32::MAX;
        let mut exact_indices: Vec<usize> = Vec::new();
        for (i, reg) in self.regions.iter().enumerate() {
            if !group_filter.is_empty() && !reg.meta.group.contains(group_filter) {
                continue;
            }
            let in_range = target_midi >= reg.meta.lokey && target_midi <= reg.meta.hikey;
            let dist = if in_range {
                (target_midi - reg.meta.pitch_keycenter).abs()
            } else {
                (target_midi - reg.meta.pitch_keycenter).abs() + 24
            };
            if dist < best_dist {
                best_dist = dist;
                exact_indices.clear();
                exact_indices.push(i);
            } else if dist == best_dist {
                exact_indices.push(i);
            }
        }
        if exact_indices.is_empty() {
            return None;
        }
        let key = target_midi * 16 + (group_filter.len() as i32);
        let cur = self.rr_cursor.entry(key).or_insert(0);
        let chosen = exact_indices[*cur % exact_indices.len()];
        *cur = cur.wrapping_add(1);
        Some(&self.regions[chosen])
    }
}

fn db_to_lin(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

fn parse_sfz_regions(sfz_text: &str) -> Vec<RegionMeta> {
    let mut out = Vec::new();
    let mut cur_group = String::new();
    for raw_line in sfz_text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        if let Some(rest) = line.strip_prefix("<group>") {
            cur_group = rest.trim().trim_start_matches("//").trim().to_ascii_lowercase();
            continue;
        }
        if !line.starts_with("<region>") {
            continue;
        }
        let mut rel_path = String::new();
        let mut pitch_keycenter = 60i32;
        let mut lokey = 0i32;
        let mut hikey = 127i32;
        let mut tune_cents = 0.0f32;
        let mut volume_db = 0.0f32;

        // Handle sample paths cleanly (no spaces in XSXB sample filenames).
        let body = line.trim_start_matches("<region>").trim();
        for tok in body.split_whitespace() {
            if let Some(v) = tok.strip_prefix("sample=") {
                rel_path = v.replace('\\', "/");
            } else if let Some(v) = tok.strip_prefix("pitch_keycenter=") {
                pitch_keycenter = v.parse::<i32>().unwrap_or(60);
            } else if let Some(v) = tok.strip_prefix("lokey=") {
                lokey = v.parse::<i32>().unwrap_or(0);
            } else if let Some(v) = tok.strip_prefix("hikey=") {
                hikey = v.parse::<i32>().unwrap_or(127);
            } else if let Some(v) = tok.strip_prefix("tune=") {
                tune_cents = v.parse::<f32>().unwrap_or(0.0);
            } else if let Some(v) = tok.strip_prefix("volume=") {
                volume_db = v.parse::<f32>().unwrap_or(0.0);
            }
        }
        if !rel_path.is_empty() {
            out.push(RegionMeta {
                rel_path,
                group: cur_group.clone(),
                pitch_keycenter,
                lokey,
                hikey,
                tune_cents,
                volume_db,
            });
        }
    }
    out
}

/// Parse pitch tokens like `"d5"`, `"ab5"`, `"bb5"`, `"fs4"`, `"c#4"`, `"e6"` into MIDI note numbers.
fn parse_pitch_token(tok: &str) -> Option<i32> {
    let s = tok.trim().to_ascii_lowercase();
    let mut chars = s.chars();
    let base = match chars.next()? {
        'c' => 0,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => return None,
    };
    let rem = chars.as_str();
    let (acc, oct_str) = if let Some(r) = rem.strip_prefix('#').or_else(|| rem.strip_prefix('s')) {
        (1, r)
    } else if let Some(r) = rem.strip_prefix('b') {
        (-1, r)
    } else {
        (0, rem)
    };
    let oct: i32 = oct_str.parse().ok()?;
    Some((oct + 1) * 12 + base + acc)
}

fn decode_flac(path: &Path) -> Result<AudioClip, String> {
    let mut reader = claxon::FlacReader::open(path)
        .map_err(|e| format!("FLAC open failed ({}): {e}", path.display()))?;
    let info = reader.streaminfo();
    let ch = info.channels as usize;
    let bps = info.bits_per_sample;
    let scale = 1.0_f32 / ((1_i64 << (bps.saturating_sub(1))) as f32);
    let mut l = Vec::new();
    let mut r = Vec::new();
    if ch == 1 {
        for s in reader.samples() {
            let v = s.map_err(|e| format!("FLAC sample error: {e}"))? as f32 * scale;
            l.push(v);
            r.push(v);
        }
    } else {
        for (frame_idx, s) in reader.samples().enumerate() {
            let v = s.map_err(|e| format!("FLAC sample error: {e}"))? as f32 * scale;
            let c = frame_idx % ch;
            if c == 0 {
                l.push(v);
            } else if c == 1 {
                r.push(v);
            }
        }
    }
    Ok(AudioClip {
        sample_rate: info.sample_rate,
        l,
        r,
    })
}

fn decode_wav(path: &Path) -> Result<AudioClip, String> {
    let mut reader = hound::WavReader::open(path)
        .map_err(|e| format!("WAV open failed ({}): {e}", path.display()))?;
    let spec = reader.spec();
    let ch = spec.channels as usize;
    let mut l = Vec::new();
    let mut r = Vec::new();
    match spec.sample_format {
        hound::SampleFormat::Float => {
            for (idx, s) in reader.samples::<f32>().enumerate() {
                let v = s.map_err(|e| format!("WAV float sample error: {e}"))?;
                let c = idx % ch;
                if c == 0 {
                    l.push(v);
                    if ch == 1 {
                        r.push(v);
                    }
                } else if c == 1 {
                    r.push(v);
                }
            }
        }
        hound::SampleFormat::Int => {
            let scale = 1.0_f32 / ((1_i64 << (spec.bits_per_sample.saturating_sub(1))) as f32);
            for (idx, s) in reader.samples::<i32>().enumerate() {
                let v = s.map_err(|e| format!("WAV int sample error: {e}"))? as f32 * scale;
                let c = idx % ch;
                if c == 0 {
                    l.push(v);
                    if ch == 1 {
                        r.push(v);
                    }
                } else if c == 1 {
                    r.push(v);
                }
            }
        }
    }
    Ok(AudioClip {
        sample_rate: spec.sample_rate,
        l,
        r,
    })
}

fn trim_leading_silence(mut clip: AudioClip) -> AudioClip {
    let thresh = 0.0025_f32;
    let mut first = 0usize;
    let max_scan = clip.l.len().min((clip.sample_rate as usize) / 2);
    for i in 0..max_scan {
        if clip.l[i].abs() > thresh || clip.r[i].abs() > thresh {
            first = i.saturating_sub(16);
            break;
        }
    }
    if first > 0 {
        clip.l.drain(0..first);
        clip.r.drain(0..first);
    }
    clip
}

fn normalize_clip_peak(mut clip: AudioClip, target_peak: f32) -> AudioClip {
    let mut peak = 0.0_f32;
    for (&lv, &rv) in clip.l.iter().zip(clip.r.iter()) {
        peak = peak.max(lv.abs()).max(rv.abs());
    }
    if peak > 0.0001 {
        let g = target_peak / peak;
        for lv in &mut clip.l {
            *lv *= g;
        }
        for rv in &mut clip.r {
            *rv *= g;
        }
    }
    clip
}

fn load_sfz_bank(name: &str, base_dir: &Path, sfz_file: &str, only_group: &str) -> Result<SampleBank, String> {
    let sfz_path = base_dir.join(sfz_file);
    let text = fs::read_to_string(&sfz_path)
        .map_err(|e| format!("Failed reading {}: {e}", sfz_path.display()))?;
    let metas = parse_sfz_regions(&text);
    let mut regions = Vec::new();
    for meta in metas {
        if !only_group.is_empty() && !meta.group.contains(only_group) {
            continue;
        }
        let sample_path = base_dir.join(&meta.rel_path);
        if !sample_path.exists() {
            continue;
        }
        let raw_clip = if meta.rel_path.to_ascii_lowercase().ends_with(".flac") {
            decode_flac(&sample_path)?
        } else {
            decode_wav(&sample_path)?
        };
        let clip = trim_leading_silence(raw_clip);
        regions.push(LoadedRegion { meta, clip });
    }
    if regions.is_empty() {
        return Err(format!("No playable regions loaded for bank '{name}' from {}", sfz_path.display()));
    }
    Ok(SampleBank {
        regions,
        rr_cursor: BTreeMap::new(),
    })
}

fn load_erhu_bank(erhu_dir: &Path) -> Result<SampleBank, String> {
    let mut regions = Vec::new();
    for (sub, group) in [("Samples/sus", "sus"), ("Samples/st", "sul_tasto")] {
        let dir = erhu_dir.join(sub);
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|de| de.path()))
            .filter(|p| p.extension().is_some_and(|ex| ex.eq_ignore_ascii_case("wav")))
            .collect();
        files.sort();
        for p in files {
            let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else { continue };
            let parts: Vec<&str> = stem.split('_').collect();
            if parts.len() < 2 {
                continue;
            }
            let Some(raw_midi) = parse_pitch_token(parts[1]) else { continue };
            // Normalize Erhu pitch center cleanly into actual concert pitch check:
            // aliexpress-erhu labels its D4-D6 range as d5-d7 (written one octave high in SFZ).
            // Shift down 12 semitones if minimum sample is >= D5 (74).
            let raw_clip = decode_wav(&p)?;
            let clip = normalize_clip_peak(trim_leading_silence(raw_clip), 0.78);
            regions.push(LoadedRegion {
                meta: RegionMeta {
                    rel_path: p.to_string_lossy().to_string(),
                    group: group.to_string(),
                    pitch_keycenter: raw_midi,
                    lokey: raw_midi - 2,
                    hikey: raw_midi + 2,
                    tune_cents: 0.0,
                    volume_db: 0.0,
                },
                clip,
            });
        }
    }
    if regions.is_empty() {
        return Err(format!("No Erhu WAV samples found under {}", erhu_dir.display()));
    }
    // Check if the Erhu pack uses octave-shifted labels (common in aliexpress-erhu: lowest note d5 = MIDI 74).
    let min_midi = regions.iter().map(|r| r.meta.pitch_keycenter).min().unwrap_or(62);
    if min_midi >= 72 {
        for r in &mut regions {
            r.meta.pitch_keycenter -= 12;
            r.meta.lokey -= 12;
            r.meta.hikey -= 12;
        }
    }
    Ok(SampleBank {
        regions,
        rr_cursor: BTreeMap::new(),
    })
}

#[inline]
fn hermite(y0: f32, y1: f32, y2: f32, y3: f32, t: f32) -> f32 {
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + c0
}

#[inline]
fn sample_hermite(buf: &[f32], pos: f64) -> f32 {
    let len = buf.len();
    if len == 0 {
        return 0.0;
    }
    let idx = pos as isize;
    let frac = (pos - idx as f64) as f32;
    let fetch = |i: isize| -> f32 {
        if i < 0 || (i as usize) >= len {
            0.0
        } else {
            buf[i as usize]
        }
    };
    hermite(fetch(idx - 1), fetch(idx), fetch(idx + 1), fetch(idx + 2), frac)
}

struct StereoMix {
    l: Vec<f32>,
    r: Vec<f32>,
    loop_frames: usize,
}

impl StereoMix {
    fn new(loop_secs: f32) -> Self {
        let loop_frames = (loop_secs * SAMPLE_RATE as f32).round() as usize;
        let total = loop_frames + (TAIL_SECS * SAMPLE_RATE as f32).round() as usize;
        Self {
            l: vec![0.0; total],
            r: vec![0.0; total],
            loop_frames,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_note(
        &mut self,
        bank: &mut SampleBank,
        group: &str,
        start_sec: f32,
        dur_sec: f32,
        target_midi: i32,
        gain: f32,
        pan: f32,
        attack_sec: f32,
        release_sec: f32,
        glide_from_semitones: f32,
        glide_sec: f32,
    ) {
        let Some(reg) = bank.pick_region(target_midi, group) else { return };
        let start = (start_sec.max(0.0) * SAMPLE_RATE as f32) as usize;
        if start >= self.l.len() {
            return;
        }
        let max_src = reg.clip.l.len();
        if max_src < 4 {
            return;
        }
        let note_len = ((dur_sec + release_sec).max(0.05) * SAMPLE_RATE as f32) as usize;
        let end = self.l.len().min(start + note_len);
        let base_semis = (target_midi - reg.meta.pitch_keycenter) as f32 + reg.meta.tune_cents / 100.0;
        let rate_base = reg.clip.sample_rate as f64 / SAMPLE_RATE as f64;
        // Clamp region volume boost to avoid clipping badly quiet SFZ entries.
        let reg_lin = db_to_lin(reg.meta.volume_db.clamp(-18.0, 9.0));
        let ang = (pan.clamp(-1.0, 1.0) * 0.5 + 0.5) * (PI * 0.5);
        let gl = ang.cos() * gain * reg_lin;
        let gr = ang.sin() * gain * reg_lin;

        let att_frames = (attack_sec.max(0.003) * SAMPLE_RATE as f32) as usize;
        let rel_frames = (release_sec.max(0.02) * SAMPLE_RATE as f32) as usize;
        let sus_end = (dur_sec.max(0.02) * SAMPLE_RATE as f32) as usize;
        let glide_frames = (glide_sec.max(0.001) * SAMPLE_RATE as f32) as usize;

        let mut src_pos = 0.0_f64;
        for i in 0..(end - start) {
            if src_pos as usize + 2 >= max_src {
                break;
            }
            let glide_semi = if glide_from_semitones != 0.0 && i < glide_frames {
                let u = 1.0 - (i as f32 / glide_frames as f32);
                glide_from_semitones * u * u
            } else {
                0.0
            };
            let pitch_mult = 2.0_f64.powf(((base_semis + glide_semi) as f64) / 12.0);
            let mut env = 1.0_f32;
            if i < att_frames {
                let u = i as f32 / att_frames as f32;
                env *= (u * PI * 0.5).sin();
            }
            if i > sus_end {
                let rem = ((i - sus_end) as f32 / rel_frames.max(1) as f32).min(1.0);
                env *= (rem * PI * 0.5).cos().max(0.0);
            }
            // Also smoothly taper the last 40ms of the raw sample if it ends naturally.
            let src_rem = (max_src as f64 - src_pos).max(0.0);
            if src_rem < 1600.0 {
                env *= (src_rem / 1600.0) as f32;
            }

            let sl = sample_hermite(&reg.clip.l, src_pos);
            let sr = sample_hermite(&reg.clip.r, src_pos);
            self.l[start + i] += sl * env * gl;
            self.r[start + i] += sr * env * gr;
            src_pos += rate_base * pitch_mult;
        }
    }

    fn render_taigu(&mut self, start_sec: f32, pitch_hz: f32, gain: f32, pan: f32, rng: &mut Rng) {
        let start = (start_sec.max(0.0) * SAMPLE_RATE as f32) as usize;
        if start >= self.l.len() {
            return;
        }
        let dur_frames = (0.52_f32 * SAMPLE_RATE as f32) as usize;
        let end = self.l.len().min(start + dur_frames);
        let ang = (pan.clamp(-1.0, 1.0) * 0.5 + 0.5) * (PI * 0.5);
        let gl = ang.cos() * gain;
        let gr = ang.sin() * gain;
        let sr = SAMPLE_RATE as f32;

        let mut phase = 0.0_f32;
        let mut phase_ov = 0.0_f32;
        let mut lp = 0.0_f32;
        for i in 0..(end - start) {
            let t = i as f32 / sr;
            // Exponential pitch-drop membrane from 1.55x -> 1.0x over ~40ms.
            let freq = pitch_hz * (1.0 + 0.55 * (-t / 0.040).exp());
            phase += 2.0 * PI * freq / sr;
            phase_ov += 2.0 * PI * (freq * 1.58) / sr;
            let body = phase.sin() * (-t / 0.19).exp()
                + 0.34 * phase_ov.sin() * (-t / 0.085).exp();
            // Short low-passed mallet transient.
            let raw_n = rng.bipolar();
            lp = lp * 0.84 + raw_n * 0.16;
            let mallet = lp * 0.55 * (-t / 0.018).exp();
            let att = (t / 0.003).min(1.0);
            let tail_fade = ((end - start - i) as f32 / 440.0).min(1.0);
            let s = (body + mallet) * att * tail_fade;
            self.l[start + i] += s * gl;
            self.r[start + i] += s * gr;
        }
    }

    fn render_muyu(&mut self, start_sec: f32, pitch_hz: f32, gain: f32, pan: f32) {
        let start = (start_sec.max(0.0) * SAMPLE_RATE as f32) as usize;
        if start >= self.l.len() {
            return;
        }
        let dur_frames = (0.14_f32 * SAMPLE_RATE as f32) as usize;
        let end = self.l.len().min(start + dur_frames);
        let ang = (pan.clamp(-1.0, 1.0) * 0.5 + 0.5) * (PI * 0.5);
        let gl = ang.cos() * gain;
        let gr = ang.sin() * gain;
        let sr = SAMPLE_RATE as f32;

        for i in 0..(end - start) {
            let t = i as f32 / sr;
            let att = (t / 0.002).min(1.0);
            let env_lo = (-t / 0.036).exp();
            let env_hi = (-t / 0.019).exp();
            let tail_fade = ((end - start - i) as f32 / 220.0).min(1.0);
            let s = ((2.0 * PI * pitch_hz * t).sin() * env_lo
                + 0.48 * (2.0 * PI * pitch_hz * 2.18 * t).sin() * env_hi)
                * att
                * tail_fade;
            self.l[start + i] += s * gl;
            self.r[start + i] += s * gr;
        }
    }

    fn render_bell(
        &mut self,
        start_sec: f32,
        pitch_hz: f32,
        dur_sec: f32,
        gain: f32,
        pan: f32,
    ) {
        let start = (start_sec.max(0.0) * SAMPLE_RATE as f32) as usize;
        if start >= self.l.len() {
            return;
        }
        let dur_frames = (dur_sec.max(0.5) * SAMPLE_RATE as f32) as usize;
        let end = self.l.len().min(start + dur_frames);
        let ang = (pan.clamp(-1.0, 1.0) * 0.5 + 0.5) * (PI * 0.5);
        let gl = ang.cos() * gain;
        let gr = ang.sin() * gain;
        let sr = SAMPLE_RATE as f32;
        let decay = (dur_sec * 0.36).max(0.4);

        for i in 0..(end - start) {
            let t = i as f32 / sr;
            let att = (t / 0.006).min(1.0);
            let beat = 0.88 + 0.12 * (2.0 * PI * 2.4 * t).sin();
            let p1 = (2.0 * PI * pitch_hz * t).sin() * (-t / decay).exp() * beat;
            let p2 = 0.44 * (2.0 * PI * pitch_hz * 2.003 * t).sin() * (-t / (decay * 0.62)).exp();
            let p3 = 0.24 * (2.0 * PI * pitch_hz * 2.756 * t).sin() * (-t / (decay * 0.34)).exp();
            let p4 = 0.12 * (2.0 * PI * pitch_hz * 4.07 * t).sin() * (-t / (decay * 0.20)).exp();
            let tail_fade = ((end - start - i) as f32 / 1200.0).min(1.0);
            let s = (p1 + p2 + p3 + p4) * 0.68 * att * tail_fade;
            self.l[start + i] += s * gl;
            self.r[start + i] += s * gr;
        }
    }

    fn render_daluo(
        &mut self,
        start_sec: f32,
        base_hz: f32,
        dur_sec: f32,
        gain: f32,
        pan: f32,
        rng: &mut Rng,
    ) {
        let start = (start_sec.max(0.0) * SAMPLE_RATE as f32) as usize;
        if start >= self.l.len() {
            return;
        }
        let dur_frames = (dur_sec.max(0.8) * SAMPLE_RATE as f32) as usize;
        let end = self.l.len().min(start + dur_frames);
        let ang = (pan.clamp(-1.0, 1.0) * 0.5 + 0.5) * (PI * 0.5);
        let gl = ang.cos() * gain;
        let gr = ang.sin() * gain;
        let sr = SAMPLE_RATE as f32;
        let ratios: [(f32, f32, f32); 7] = [
            (1.00, 0.55, 0.58),
            (1.39, 0.34, 0.48),
            (1.93, 0.28, 0.38),
            (2.47, 0.22, 0.30),
            (3.19, 0.16, 0.24),
            (4.11, 0.12, 0.18),
            (5.23, 0.08, 0.14),
        ];
        let mut phases = [0.0_f32; 7];
        let mut lp = 0.0_f32;
        for i in 0..(end - start) {
            let t = i as f32 / sr;
            // Subtle downward pitch sag on initial bronze impact.
            let sag = 1.0 - 0.032 * (-t / 0.18).exp();
            let mut acc = 0.0_f32;
            for (k, &(ratio, amp, dec_mult)) in ratios.iter().enumerate() {
                phases[k] += 2.0 * PI * (base_hz * ratio * sag) / sr;
                let dec = (dur_sec * dec_mult).max(0.25);
                let shimmer = 0.88 + 0.12 * (2.0 * PI * (1.8 + k as f32 * 0.7) * t).sin();
                acc += phases[k].sin() * amp * (-t / dec).exp() * shimmer;
            }
            // Explosive low-passed bronze strike transient.
            let raw_n = rng.bipolar();
            lp = lp * 0.76 + raw_n * 0.24;
            let hit = lp * 0.72 * (-t / 0.065).exp();
            let att = (t / 0.005).min(1.0);
            let tail_fade = ((end - start - i) as f32 / 1800.0).min(1.0);
            let s = (acc * 0.52 + hit) * att * tail_fade;
            self.l[start + i] += s * gl;
            self.r[start + i] += s * gr;
        }
    }

    fn render_cymbal(
        &mut self,
        start_sec: f32,
        dur_sec: f32,
        gain: f32,
        pan: f32,
        rng: &mut Rng,
    ) {
        let start = (start_sec.max(0.0) * SAMPLE_RATE as f32) as usize;
        if start >= self.l.len() {
            return;
        }
        let dur_frames = (dur_sec.max(0.2) * SAMPLE_RATE as f32) as usize;
        let end = self.l.len().min(start + dur_frames);
        let ang = (pan.clamp(-1.0, 1.0) * 0.5 + 0.5) * (PI * 0.5);
        let gl = ang.cos() * gain;
        let gr = ang.sin() * gain;
        let sr = SAMPLE_RATE as f32;
        let freqs: [f32; 5] = [2910.0, 3680.0, 4490.0, 5570.0, 6780.0];
        let mut prev_n = 0.0_f32;
        let mut hp = 0.0_f32;
        let decay = (dur_sec * 0.28).max(0.08);
        for i in 0..(end - start) {
            let t = i as f32 / sr;
            let n = rng.bipolar();
            hp = 0.88 * (hp + n - prev_n);
            prev_n = n;
            let mut ring = 0.0_f32;
            for (k, &f) in freqs.iter().enumerate() {
                ring += (2.0 * PI * f * t).sin() * (0.14 - k as f32 * 0.015);
            }
            let att = (t / 0.004).min(1.0);
            let env = (-t / decay).exp();
            let tail_fade = ((end - start - i) as f32 / 600.0).min(1.0);
            let s = (hp * 0.62 + ring * 0.40) * att * env * tail_fade;
            self.l[start + i] += s * gl;
            self.r[start + i] += s * gr;
        }
    }

    fn render_war_horn(
        &mut self,
        start_sec: f32,
        dur_sec: f32,
        freq_hz: f32,
        gain: f32,
        pan: f32,
    ) {
        let start = (start_sec.max(0.0) * SAMPLE_RATE as f32) as usize;
        if start >= self.l.len() {
            return;
        }
        let dur_frames = (dur_sec.max(0.4) * SAMPLE_RATE as f32) as usize;
        let end = self.l.len().min(start + dur_frames);
        let ang = (pan.clamp(-1.0, 1.0) * 0.5 + 0.5) * (PI * 0.5);
        let gl = ang.cos() * gain;
        let gr = ang.sin() * gain;
        let sr = SAMPLE_RATE as f32;
        let total = (end - start).max(1) as f32;
        let voices: [(f32, f32); 3] = [(1.0, 0.52), (1.5, 0.30), (2.0, 0.18)];
        let mut lp = 0.0_f32;

        for i in 0..(end - start) {
            let t = i as f32 / sr;
            let u = i as f32 / total;
            // Smooth swell up and dramatic brassy hold then release.
            let env = if u < 0.22 {
                (u / 0.22 * PI * 0.5).sin()
            } else if u > 0.72 {
                ((1.0 - u) / 0.28 * PI * 0.5).sin().max(0.0)
            } else {
                1.0
            };
            let vib = 1.0 + 0.004 * (2.0 * PI * 4.2 * t).sin();
            let mut raw = 0.0_f32;
            for &(mult, vgain) in &voices {
                let f = freq_hz * mult * vib;
                let mut hsum = 0.0_f32;
                for h in 1..=6 {
                    let hf = h as f32;
                    hsum += (2.0 * PI * f * hf * t).sin() / (hf * hf.sqrt());
                }
                raw += hsum * vgain;
            }
            // Gentle one-pole low-pass sweep: 220 -> 520 -> 260 Hz.
            let cutoff = if u < 0.45 {
                220.0 + (520.0 - 220.0) * (u / 0.45)
            } else {
                520.0 - (520.0 - 260.0) * ((u - 0.45) / 0.55)
            };
            let alpha = (2.0 * PI * cutoff / sr).clamp(0.01, 0.45);
            lp += alpha * (raw - lp);
            let s = lp * 0.60 * env;
            self.l[start + i] += s * gl;
            self.r[start + i] += s * gr;
        }
    }

    fn apply_hall_reverb(&mut self, wet: f32) {
        // Warm 8-comb stereo mountain-hall reverb with high-frequency damping.
        let delays_l: [usize; 4] = [1557, 1617, 1491, 1422];
        let delays_r: [usize; 4] = [1580, 1640, 1514, 1445];
        let allpass_d: [usize; 2] = [225, 556];
        let feedback = 0.75_f32;
        let damp = 0.44_f32;

        let n = self.l.len();
        let mut wet_l = vec![0.0_f32; n];
        let mut wet_r = vec![0.0_f32; n];
        let predelay = (0.028 * SAMPLE_RATE as f32) as usize;

        let process_side = |input: &[f32], delays: [usize; 4], out: &mut [f32]| {
            let mut combs: Vec<(Vec<f32>, usize, f32)> = delays
                .iter()
                .map(|&d| (vec![0.0_f32; d], 0usize, 0.0_f32))
                .collect();
            let mut aps: Vec<(Vec<f32>, usize)> = allpass_d
                .iter()
                .map(|&d| (vec![0.0_f32; d], 0usize))
                .collect();
            for i in 0..n {
                let x = if i >= predelay { input[i - predelay] } else { 0.0 };
                let mut acc = 0.0_f32;
                for (buf, idx, lp) in &mut combs {
                    let y = buf[*idx];
                    *lp = y * (1.0 - damp) + (*lp) * damp;
                    buf[*idx] = x + (*lp) * feedback;
                    *idx = (*idx + 1) % buf.len();
                    acc += y;
                }
                let mut s = acc * 0.25;
                for (buf, idx) in &mut aps {
                    let b = buf[*idx];
                    let y = -s + b;
                    buf[*idx] = s + b * 0.5;
                    *idx = (*idx + 1) % buf.len();
                    s = y;
                }
                out[i] = s;
            }
        };

        process_side(&self.l, delays_l, &mut wet_l);
        process_side(&self.r, delays_r, &mut wet_r);
        for i in 0..n {
            // Subtle stereo cross-blend for natural mountain space.
            self.l[i] += (wet_l[i] * 0.80 + wet_r[i] * 0.20) * wet;
            self.r[i] += (wet_r[i] * 0.80 + wet_l[i] * 0.20) * wet;
        }
    }

    fn fold_and_master(&self, peak_target_db: f32) -> (Vec<f32>, Vec<f32>) {
        let n = self.loop_frames;
        let mut l = vec![0.0_f32; n];
        let mut r = vec![0.0_f32; n];
        l[..n].copy_from_slice(&self.l[..n]);
        r[..n].copy_from_slice(&self.r[..n]);
        // Fold decay tail smoothly across loop head.
        let tail_len = (self.l.len() - n).min(n);
        for i in 0..tail_len {
            let fade = 1.0 - (i as f32 / tail_len as f32);
            let w = fade * fade;
            l[i] += self.l[n + i] * w;
            r[i] += self.r[n + i] * w;
        }
        // Smoothly close any tiny residual discontinuity at the loop boundary over 256 samples.
        let xlen = 256usize.min(n / 16);
        let dl = l[n - 1] - l[0];
        let dr = r[n - 1] - r[0];
        for i in 0..xlen {
            let w = 1.0 - (i as f32 / xlen as f32);
            let s = w * w;
            l[i] += dl * s;
            r[i] += dr * s;
        }
        // Gentle musical soft saturation & peak normalization.
        let mut peak = 0.0_f32;
        for i in 0..n {
            l[i] = (l[i] * 1.15).tanh();
            r[i] = (r[i] * 1.15).tanh();
            peak = peak.max(l[i].abs()).max(r[i].abs());
        }
        let target_lin = db_to_lin(peak_target_db);
        if peak > 0.0001 {
            let g = target_lin / peak;
            for i in 0..n {
                l[i] *= g;
                r[i] *= g;
            }
        }
        (l, r)
    }
}

fn gz_roll(
    mix: &mut StereoMix,
    gz: &mut SampleBank,
    rng: &mut Rng,
    start_sec: f32,
    notes: &[i32],
    dur_sec: f32,
    gain: f32,
    pan: f32,
) {
    let mut t = start_sec;
    for (idx, &m) in notes.iter().enumerate() {
        let jitter = rng.bipolar() * 0.009;
        let vel = gain * (0.82 + 0.18 * (idx as f32 / notes.len().max(1) as f32));
        let p = (pan + (idx as f32 - 1.0) * 0.12).clamp(-0.75, 0.75);
        mix.render_note(gz, "pluck", (t + jitter).max(0.0), dur_sec, m, vel, p, 0.005, 1.35, 0.0, 0.0);
        t += 0.032 + rng.bipolar().abs() * 0.014;
    }
}

fn gz_gliss(
    mix: &mut StereoMix,
    gz: &mut SampleBank,
    rng: &mut Rng,
    start_sec: f32,
    notes: &[i32],
    dur_sec: f32,
    gain: f32,
    pan: f32,
) {
    let mut t = start_sec;
    for (idx, &m) in notes.iter().enumerate() {
        let frac = idx as f32 / notes.len().max(1) as f32;
        let vel = gain * (0.76 + 0.24 * frac);
        let p = (pan + (frac - 0.5) * 0.50).clamp(-0.80, 0.80);
        mix.render_note(
            gz,
            "pluck",
            (t + rng.bipolar() * 0.004).max(0.0),
            dur_sec,
            m,
            vel,
            p,
            0.003,
            0.65,
            0.0,
            0.0,
        );
        t += 0.016 + rng.bipolar().abs() * 0.005;
    }
}

/// "Misty Peak Dawn" (48.0s loop, ~66 BPM, D major pentatonic: D E F# A B).
/// Sparse 3-instrument wuxia opening: Guzheng ripples, breathy Xiao lead, soft Erhu response.
fn compose_title(gz: &mut SampleBank, xiao: &mut SampleBank, erhu: &mut SampleBank) -> (Vec<f32>, Vec<f32>) {
    let beat = 60.0 / 66.0; // 0.909s
    let bar = beat * 3.0;   // 2.727s (gentle triple-feel sway)
    let loop_secs = bar * 16.0; // ~43.6s -> exact 16 bars!
    let mut mix = StereoMix::new(loop_secs);
    let mut rng = Rng::new(2026_0001);

    // Subtle Guzheng foundation across 16 bars (low drone plucks + rolled 3-note pentatonic arpeggios).
    let gz_bars: [(&[i32], i32); 16] = [
        (&[50, 57, 62], 38), // D
        (&[57, 64, 69], 45), // A
        (&[59, 62, 66], 47), // B
        (&[54, 57, 62], 42), // F#
        (&[50, 57, 64], 38), // D
        (&[57, 62, 66], 45), // A
        (&[59, 66, 71], 47), // B
        (&[57, 62, 69], 45), // A
        (&[50, 57, 62], 38), // D
        (&[59, 62, 66], 47), // B
        (&[57, 64, 69], 45), // A
        (&[54, 59, 62], 42), // F#
        (&[50, 57, 62], 38), // D
        (&[57, 62, 69], 45), // A
        (&[50, 54, 57], 38), // D
        (&[57, 62, 64], 45), // A -> resolves smoothly back into bar 1 D
    ];
    for (b, (roll, bass)) in gz_bars.iter().enumerate() {
        let t0 = b as f32 * bar;
        // Soft low bass anchor pluck on beat 1
        mix.render_note(gz, "pluck", t0, beat * 2.8, *bass, 0.34, -0.25, 0.006, 1.8, 0.0, 0.0);
        // Rolled chord on beat 1.15
        gz_roll(&mut mix, gz, &mut rng, t0 + beat * 0.25, roll, beat * 2.4, 0.30, -0.15);
        // Occasional gentle high sparkle answer on beat 2.5
        if b % 2 == 1 {
            let hi = roll[roll.len() - 1] + 12;
            mix.render_note(gz, "pluck", t0 + beat * 2.0 + rng.bipolar() * 0.012, beat * 1.4, hi, 0.20, 0.28, 0.004, 1.2, 0.0, 0.0);
        }
    }

    // Xiao flute melody enters on bar 5 (leaves bars 1-4 pure Guzheng atmosphere).
    let xiao_phrase: &[(f32, f32, i32, f32, f32)] = &[
        // (start_bar, dur_beats, midi, gain, glide_from_semi)
        (4.0, 2.2, 69, 0.56, -2.0),  // A4
        (5.0, 1.4, 71, 0.50, 0.0),   // B4
        (5.5, 2.4, 74, 0.58, -2.0),  // D5
        (6.6, 1.8, 71, 0.48, 2.0),   // B4
        (7.4, 2.6, 69, 0.52, 0.0),   // A4 (breathe)
        // Rest through bar 9-10 while Erhu speaks
        (11.0, 2.2, 74, 0.54, -2.0), // D5
        (12.0, 1.6, 76, 0.58, 0.0),  // E5
        (12.6, 2.5, 74, 0.52, 0.0),  // D5
        (13.8, 2.4, 69, 0.44, 2.0),  // A4 fading gently
    ];
    for &(b, db, midi, g, glide) in xiao_phrase {
        let t = b * bar + rng.bipolar() * 0.015;
        mix.render_note(xiao, "vibrato", t, db * beat, midi, g, 0.18, 0.14, 0.55, glide, 0.16);
    }

    // Warm Erhu call-and-response enters bars 9-12, singing cleanly over the Guzheng.
    let erhu_phrase: &[(f32, f32, i32, f32, f32)] = &[
        (8.0, 2.5, 62, 0.34, -2.0),  // D4
        (9.0, 2.0, 66, 0.38, -2.0),  // F#4
        (9.8, 2.3, 69, 0.40, -2.0),  // A4
        (10.6, 1.8, 66, 0.32, 2.0),  // F#4
    ];
    for &(b, db, midi, g, glide) in erhu_phrase {
        let t = b * bar + rng.bipolar() * 0.014;
        mix.render_note(erhu, "sul_tasto", t, db * beat, midi, g, -0.20, 0.18, 0.65, glide, 0.22);
    }

    mix.apply_hall_reverb(0.24);
    mix.fold_and_master(-1.5)
}

/// "Willow Ford Courtyard" (40.0s loop, ~72 BPM, G major pentatonic: G A B D E).
/// Cozy village courtyard: intimate finger-plucked Guzheng + gentle Xiao bamboo flute answers. Zero drums.
fn compose_peaceful(gz: &mut SampleBank, xiao: &mut SampleBank) -> (Vec<f32>, Vec<f32>) {
    let beat = 60.0 / 72.0; // 0.833s
    let bar = beat * 4.0;   // 3.333s
    let loop_secs = bar * 12.0; // 40.0s exact
    let mut mix = StereoMix::new(loop_secs);
    let mut rng = Rng::new(2026_0002);

    let gz_prog: [(i32, [i32; 4]); 12] = [
        (43, [55, 59, 62, 67]), // G
        (45, [57, 62, 64, 69]), // A
        (47, [59, 62, 67, 71]), // B
        (50, [62, 67, 69, 74]), // D
        (43, [55, 62, 67, 69]), // G
        (40, [52, 59, 64, 67]), // E
        (45, [57, 64, 69, 71]), // A
        (50, [57, 62, 67, 69]), // D
        (43, [55, 59, 62, 67]), // G
        (40, [52, 59, 62, 64]), // E
        (45, [57, 62, 64, 69]), // A
        (50, [55, 59, 62, 67]), // G-ish turnaround
    ];
    for (b, (bass, pat)) in gz_prog.iter().enumerate() {
        let t0 = b as f32 * bar;
        mix.render_note(gz, "pluck", t0, beat * 3.4, *bass, 0.30, -0.22, 0.006, 1.4, 0.0, 0.0);
        // Gentle fingerpicking with natural breathing gaps (beat 3.5 rests)
        for (k, &note) in pat.iter().enumerate() {
            let offset = match k {
                0 => 0.5,
                1 => 1.5,
                2 => 2.0,
                _ => 3.0,
            };
            let t = t0 + offset * beat + rng.bipolar() * 0.011;
            let vel = if k == 0 { 0.28 } else if k == 2 { 0.26 } else { 0.20 };
            let pan = -0.18 + (k as f32) * 0.14;
            mix.render_note(gz, "pluck", t, beat * 1.9, note, vel, pan, 0.004, 1.1, 0.0, 0.0);
        }
    }

    // Soft Xiao bamboo flute calls on alternating bars, leaving plenty of courtyard silence.
    let xiao_lines: &[(f32, f32, i32, f32, f32)] = &[
        (1.0, 2.2, 74, 0.50, -2.0), // D5
        (1.6, 1.8, 76, 0.46, 0.0),  // E5
        (2.1, 2.8, 71, 0.50, 2.0),  // B4
        // Rest bar 4
        (4.5, 2.0, 67, 0.46, -2.0), // G4
        (5.1, 1.6, 69, 0.48, 0.0),  // A4
        (5.6, 2.4, 71, 0.52, 0.0),  // B4
        (6.4, 2.5, 67, 0.42, 2.0),  // G4
        // Rest bar 8
        (8.8, 2.2, 74, 0.52, -2.0), // D5
        (9.5, 2.4, 71, 0.46, 0.0),  // B4
        (10.4, 2.8, 69, 0.42, 0.0), // A4
    ];
    for &(b, db, midi, g, glide) in xiao_lines {
        let t = b * bar + rng.bipolar() * 0.015;
        mix.render_note(xiao, "vibrato", t, db * beat, midi, g, 0.20, 0.14, 0.55, glide, 0.16);
    }

    mix.apply_hall_reverb(0.20);
    mix.fold_and_master(-1.8)
}

/// "Wandering Clouds, Jianghu Road" (~49.2s loop, 78 BPM, A minor pentatonic: A C D E G).
/// Spacious travelling Guzheng ostinato, soulful Erhu lead bars 1-8, airy Xiao reply bars 9-14.
fn compose_wilderness(gz: &mut SampleBank, xiao: &mut SampleBank, erhu: &mut SampleBank) -> (Vec<f32>, Vec<f32>) {
    let beat = 60.0 / 78.0;
    let bar = beat * 4.0;
    let loop_secs = bar * 16.0;
    let mut mix = StereoMix::new(loop_secs);
    let mut rng = Rng::new(2026_0003);

    let gz_prog: [(i32, [i32; 4]); 16] = [
        (45, [57, 60, 64, 67]), // Am
        (48, [60, 64, 67, 72]), // C
        (50, [57, 62, 67, 69]), // Dm/D
        (43, [55, 59, 62, 67]), // G
        (45, [57, 60, 64, 69]), // Am
        (43, [55, 60, 62, 67]), // G
        (48, [60, 64, 69, 72]), // C
        (40, [52, 57, 64, 67]), // Em
        (45, [57, 60, 64, 67]), // Am
        (50, [57, 62, 69, 72]), // D
        (48, [60, 64, 67, 72]), // C
        (43, [55, 59, 64, 67]), // G
        (45, [57, 60, 64, 69]), // Am
        (40, [52, 57, 60, 64]), // Em
        (43, [55, 60, 64, 67]), // G wind-down
        (45, [57, 64, 69, 64]), // Am turnaround
    ];
    for (b, (bass, pat)) in gz_prog.iter().enumerate() {
        let t0 = b as f32 * bar;
        let base_g = if b >= 14 { 0.24 } else { 0.28 };
        mix.render_note(gz, "pluck", t0, beat * 3.5, *bass, base_g, -0.25, 0.006, 1.5, 0.0, 0.0);
        if b < 14 {
            for (k, &note) in pat.iter().enumerate() {
                let offset = match k {
                    0 => 0.5,
                    1 => 1.5,
                    2 => 2.5,
                    _ => 3.25,
                };
                let t = t0 + offset * beat + rng.bipolar() * 0.012;
                let vel = if k == 0 { 0.24 } else { 0.19 };
                let pan = -0.20 + (k as f32) * 0.14;
                mix.render_note(gz, "pluck", t, beat * 1.8, note, vel, pan, 0.004, 1.2, 0.0, 0.0);
            }
        } else {
            gz_roll(&mut mix, gz, &mut rng, t0 + beat * 0.5, &pat[..3], beat * 2.8, 0.24, -0.10);
        }
    }

    // Soulful bowed Erhu melody across bars 1-8.
    let erhu_lines: &[(f32, f32, i32, f32, f32)] = &[
        (0.5, 2.4, 69, 0.30, -2.0), // A4
        (1.3, 1.5, 72, 0.31, -2.0), // C5
        (1.8, 2.6, 74, 0.33, 0.0),  // D5
        (2.8, 2.0, 72, 0.28, 2.0),  // C5
        (3.5, 2.8, 67, 0.28, -2.0), // G4
        (4.8, 2.2, 69, 0.30, -2.0), // A4
        (5.5, 1.8, 76, 0.33, -2.0), // E5
        (6.2, 2.2, 74, 0.30, 0.0),  // D5
        (7.0, 2.8, 69, 0.27, 2.0),  // A4 resting back to road
    ];
    for &(b, db, midi, g, glide) in erhu_lines {
        let t = b * bar + rng.bipolar() * 0.015;
        mix.render_note(erhu, "sus", t, db * beat, midi, g, -0.18, 0.14, 0.55, glide, 0.18);
    }

    // Airy Xiao vibrato answers bars 9-14.
    let xiao_lines: &[(f32, f32, i32, f32, f32)] = &[
        (8.4, 2.4, 72, 0.52, -2.0),  // C5
        (9.2, 2.0, 74, 0.54, 0.0),   // D5
        (9.9, 2.6, 76, 0.56, -2.0),  // E5
        (10.9, 2.2, 74, 0.50, 0.0),  // D5
        (11.8, 2.6, 72, 0.48, 2.0),  // C5
        (12.8, 2.4, 69, 0.46, 0.0),  // A4
        (13.6, 2.6, 67, 0.42, -2.0), // G4 fading
    ];
    for &(b, db, midi, g, glide) in xiao_lines {
        let t = b * bar + rng.bipolar() * 0.016;
        mix.render_note(xiao, "vibrato", t, db * beat, midi, g, 0.22, 0.15, 0.60, glide, 0.16);
    }

    mix.apply_hall_reverb(0.26);
    mix.fold_and_master(-1.6)
}

/// "Cloud-Capped Mountain Hall" (48.0s loop, 60 BPM, E minor / G pentatonic: E G A B D).
/// Deep temple bells every 4 bars, sparse muyu knocks, open-fifth Guzheng, solemn Xiao & Erhu.
fn compose_sect(gz: &mut SampleBank, xiao: &mut SampleBank, erhu: &mut SampleBank) -> (Vec<f32>, Vec<f32>) {
    let beat = 1.0_f32; // 60 BPM
    let bar = beat * 4.0;   // 4.0s
    let loop_secs = bar * 12.0; // 48.0s
    let mut mix = StereoMix::new(loop_secs);
    let mut rng = Rng::new(2026_0004);

    // Deep bronze temple bells on bars 1, 5, 9.
    mix.render_bell(0.0, 164.81, 5.2, 0.26, -0.15);   // E3
    mix.render_bell(4.0 * bar, 246.94, 4.8, 0.22, 0.18); // B3
    mix.render_bell(8.0 * bar, 164.81, 5.2, 0.25, -0.12); // E3

    let gz_bars: [(&[i32], i32); 12] = [
        (&[52, 59, 64], 40), // E5 open
        (&[55, 62, 67], 43), // G5
        (&[57, 64, 69], 45), // A5
        (&[59, 66, 71], 47), // B5
        (&[52, 59, 64], 40), // E5
        (&[50, 57, 62], 38), // D5
        (&[55, 62, 67], 43), // G5
        (&[57, 64, 69], 45), // A5
        (&[52, 59, 64], 40), // E5
        (&[55, 62, 67], 43), // G5
        (&[59, 62, 67], 47), // B/G
        (&[52, 59, 64], 40), // E5 resolve
    ];
    for (b, (roll, bass)) in gz_bars.iter().enumerate() {
        let t0 = b as f32 * bar;
        mix.render_note(gz, "pluck", t0 + 0.05, beat * 3.6, *bass, 0.30, -0.20, 0.008, 1.8, 0.0, 0.0);
        gz_roll(&mut mix, gz, &mut rng, t0 + beat * 1.0, roll, beat * 2.8, 0.26, -0.05);
        // Sparse meditative muyu wooden temple knocks on quiet off-beats.
        if b % 2 == 0 {
            mix.render_muyu(t0 + beat * 2.5, 420.0, 0.16, 0.28);
            mix.render_muyu(t0 + beat * 3.5, 385.0, 0.12, 0.28);
        }
    }

    // Solemn sustained Xiao long tones.
    let xiao_lines: &[(f32, f32, i32, f32, f32)] = &[
        (0.8, 2.8, 64, 0.56, 0.0),   // E4
        (2.0, 2.5, 67, 0.54, -2.0),  // G4
        (3.0, 3.0, 71, 0.56, 0.0),   // B4
        (4.5, 2.8, 69, 0.52, 2.0),   // A4
        (5.5, 3.2, 64, 0.54, 0.0),   // E4
        (10.2, 2.8, 67, 0.50, -2.0), // G4
        (11.1, 3.0, 64, 0.48, 0.0),  // E4 returning to bell
    ];
    for &(b, db, midi, g, glide) in xiao_lines {
        let t = b * bar + rng.bipolar() * 0.015;
        mix.render_note(xiao, "sustain", t, db * beat, midi, g, 0.16, 0.22, 0.70, glide, 0.20);
    }

    // Gentle Erhu sul_tasto response bars 7-10.
    let erhu_lines: &[(f32, f32, i32, f32, f32)] = &[
        (6.3, 2.8, 64, 0.34, -2.0), // E4
        (7.3, 2.6, 67, 0.36, 0.0),  // G4
        (8.4, 2.8, 69, 0.38, -2.0), // A4
        (9.3, 2.8, 67, 0.32, 2.0),  // G4
    ];
    for &(b, db, midi, g, glide) in erhu_lines {
        let t = b * bar + rng.bipolar() * 0.016;
        mix.render_note(erhu, "sul_tasto", t, db * beat, midi, g, -0.22, 0.24, 0.75, glide, 0.24);
    }

    mix.apply_hall_reverb(0.30);
    mix.fold_and_master(-1.8)
}

/// "Sealed Tomb of Ancient Qi" (~51.4s loop, 56 BPM, D minor pentatonic with Eb/Ab tension).
/// Sparse subterranean stillness: deep Guzheng resonance, low Xiao sighs, eerie Erhu sul_tasto slides.
fn compose_dungeon(gz: &mut SampleBank, xiao: &mut SampleBank, erhu: &mut SampleBank) -> (Vec<f32>, Vec<f32>) {
    let beat = 60.0 / 56.0;
    let bar = beat * 4.0;
    let loop_secs = bar * 12.0;
    let mut mix = StereoMix::new(loop_secs);
    let mut rng = Rng::new(2026_0005);

    // Distant cavernous bronze bells every 6 bars.
    mix.render_bell(0.0, 73.42, 6.0, 0.28, -0.10);      // D2
    mix.render_bell(6.0 * bar, 110.00, 5.5, 0.22, 0.14); // A2

    // Sparse low Guzheng plucks echoing in stone chambers.
    let gz_events: &[(f32, i32, f32, f32)] = &[
        (0.25, 38, 0.34, -0.25), // D2
        (1.0, 45, 0.26, 0.18),   // A2
        (1.75, 41, 0.24, -0.15), // F2
        (2.5, 44, 0.22, 0.22),   // Ab2 tense
        (3.25, 38, 0.30, -0.20), // D2
        (4.1, 43, 0.26, 0.15),   // G2
        (5.0, 39, 0.24, -0.22),  // Eb2 tense
        (5.8, 38, 0.28, 0.12),   // D2
        (6.6, 45, 0.28, -0.18),  // A2
        (7.5, 41, 0.24, 0.20),   // F2
        (8.4, 44, 0.22, -0.16),  // Ab2
        (9.2, 43, 0.26, 0.14),   // G2
        (10.1, 39, 0.24, -0.20), // Eb2
        (11.1, 38, 0.30, -0.10), // D2
    ];
    for &(b, midi, g, pan) in gz_events {
        mix.render_note(gz, "pluck", b * bar + rng.bipolar() * 0.02, beat * 3.8, midi, g, pan, 0.010, 2.2, 0.0, 0.0);
    }

    // Low breathy Xiao sustain tones (MIDI 54..62).
    let xiao_lines: &[(f32, f32, i32, f32, f32)] = &[
        (0.6, 3.0, 57, 0.48, 0.0),  // A3
        (2.2, 2.8, 55, 0.46, -1.0), // G3
        (4.4, 3.2, 54, 0.46, 0.0),  // F#3 dark shadow
        (6.8, 3.0, 62, 0.46, -2.0), // D4
        (9.6, 3.2, 57, 0.44, 1.0),  // A3 fading down
    ];
    for &(b, db, midi, g, glide) in xiao_lines {
        mix.render_note(xiao, "sustain", b * bar, db * beat, midi, g, 0.22, 0.30, 0.90, glide, 0.28);
    }

    // Eerie high Erhu sul_tasto slow slides.
    let erhu_lines: &[(f32, f32, i32, f32, f32)] = &[
        (3.1, 3.0, 74, 0.24, -1.0), // D5
        (5.2, 2.8, 75, 0.22, -1.0), // Eb5 tense slide
        (7.9, 3.0, 72, 0.24, 1.0),  // C5
        (10.5, 3.0, 69, 0.22, -2.0), // A4
    ];
    for &(b, db, midi, g, glide) in erhu_lines {
        mix.render_note(erhu, "sul_tasto", b * bar, db * beat, midi, g, -0.26, 0.35, 1.0, glide, 0.36);
    }

    mix.apply_hall_reverb(0.38);
    mix.fold_and_master(-2.0)
}

/// "Jade Palace Above the Nine Heavens" (~46.5s loop, 62 BPM, 3/4, C major pentatonic).
/// Shimmering upper-register Guzheng rolls, jade bell chimes, soaring Xiao & silky Erhu.
fn compose_celestial(gz: &mut SampleBank, xiao: &mut SampleBank, erhu: &mut SampleBank) -> (Vec<f32>, Vec<f32>) {
    let beat = 60.0 / 62.0;
    let bar = beat * 3.0;
    let loop_secs = bar * 16.0;
    let mut mix = StereoMix::new(loop_secs);
    let mut rng = Rng::new(2026_0006);

    // High cascaded Guzheng rolls in upper registers.
    let gz_rolls: [&[i32]; 16] = [
        &[60, 64, 67, 72],
        &[62, 67, 69, 74],
        &[64, 67, 72, 76],
        &[67, 72, 74, 79],
        &[60, 67, 72, 76],
        &[69, 72, 76, 81],
        &[67, 74, 76, 79],
        &[64, 67, 72, 74],
        &[60, 64, 67, 72],
        &[67, 72, 76, 79],
        &[69, 74, 76, 81],
        &[72, 76, 79, 84],
        &[67, 72, 74, 79],
        &[64, 69, 72, 76],
        &[62, 67, 72, 74],
        &[60, 64, 67, 72],
    ];
    for (b, roll) in gz_rolls.iter().enumerate() {
        let t0 = b as f32 * bar;
        gz_roll(&mut mix, gz, &mut rng, t0, roll, beat * 2.7, 0.24, -0.10);
        if b % 2 == 1 {
            let hi = (roll[roll.len() - 1] + 2).min(86);
            mix.render_note(gz, "pluck", t0 + beat * 1.8, beat * 1.4, hi, 0.16, 0.30, 0.005, 1.3, 0.0, 0.0);
        }
    }

    // Delicate jade chime accents (soft 0.10..0.14 gain).
    let chimes: &[(f32, f32, f32, f32)] = &[
        (0.0, 523.25, 0.11, -0.30),  // C5
        (2.0, 783.99, 0.12, 0.32),   // G5
        (4.0, 1174.66, 0.10, -0.25), // D6
        (6.5, 1318.51, 0.10, 0.28),  // E6
        (8.0, 783.99, 0.12, -0.28),  // G5
        (10.5, 1174.66, 0.10, 0.30), // D6
        (12.0, 1318.51, 0.10, -0.22), // E6
        (14.5, 523.25, 0.11, 0.24),  // C5
    ];
    for &(b, hz, g, pan) in chimes {
        mix.render_bell(b * bar, hz, 3.6, g, pan);
    }

    // Soaring Xiao vibrato upper melody.
    let xiao_lines: &[(f32, f32, i32, f32, f32)] = &[
        (1.0, 2.5, 72, 0.50, -2.0),  // C5
        (2.1, 2.2, 76, 0.52, 0.0),   // E5
        (3.0, 2.8, 79, 0.54, -2.0),  // G5
        (4.4, 2.4, 76, 0.48, 2.0),   // E5
        (5.5, 2.6, 74, 0.46, 0.0),   // D5
        (10.0, 2.6, 79, 0.52, -2.0), // G5
        (11.1, 2.8, 81, 0.50, 0.0),  // A5
        (12.4, 2.6, 79, 0.48, 0.0),  // G5
        (13.6, 2.8, 76, 0.46, 2.0),  // E5
    ];
    for &(b, db, midi, g, glide) in xiao_lines {
        mix.render_note(xiao, "vibrato", b * bar, db * beat, midi, g, 0.18, 0.18, 0.70, glide, 0.18);
    }

    // Silky Erhu sul_tasto counter-line bars 6-10.
    let erhu_lines: &[(f32, f32, i32, f32, f32)] = &[
        (6.0, 2.6, 72, 0.30, -2.0), // C5
        (7.1, 2.4, 74, 0.32, 0.0),  // D5
        (8.2, 2.8, 76, 0.34, -2.0), // E5
        (9.2, 2.4, 72, 0.28, 2.0),  // C5
    ];
    for &(b, db, midi, g, glide) in erhu_lines {
        mix.render_note(erhu, "sul_tasto", b * bar, db * beat, midi, g, -0.22, 0.22, 0.75, glide, 0.22);
    }

    mix.apply_hall_reverb(0.36);
    mix.fold_and_master(-1.6)
}

/// "Drunken Blossom Teahouse" (40.0s loop, 96 BPM, 4/4, C major pentatonic).
/// Lively syncopated Guzheng, wooden clapper taps, dancing staccato+vibrato Xiao, playful Erhu.
fn compose_inn(gz: &mut SampleBank, xiao: &mut SampleBank, erhu: &mut SampleBank) -> (Vec<f32>, Vec<f32>) {
    let beat = 60.0 / 96.0;
    let bar = beat * 4.0;
    let loop_secs = bar * 16.0;
    let mut mix = StereoMix::new(loop_secs);
    let mut rng = Rng::new(2026_0007);

    let gz_chords: [(i32, [i32; 4]); 16] = [
        (48, [60, 64, 67, 72]), // C
        (45, [57, 60, 64, 69]), // Am
        (43, [55, 59, 62, 67]), // G
        (50, [57, 62, 67, 69]), // D
        (48, [60, 64, 67, 74]), // C
        (40, [55, 59, 64, 67]), // Em
        (45, [57, 60, 67, 69]), // Am
        (43, [55, 62, 64, 67]), // G
        (48, [60, 64, 67, 72]), // C
        (43, [55, 59, 64, 67]), // G
        (45, [57, 60, 64, 72]), // Am
        (50, [57, 62, 69, 72]), // D
        (48, [60, 64, 67, 76]), // C
        (45, [57, 62, 64, 69]), // Am
        (43, [55, 59, 62, 67]), // G
        (48, [60, 64, 67, 72]), // C turnaround
    ];
    for (b, (bass, notes)) in gz_chords.iter().enumerate() {
        let t0 = b as f32 * bar;
        // Bouncy two-feel bass + syncopated mid-chord plucks.
        mix.render_note(gz, "pluck", t0, beat * 1.4, *bass, 0.30, -0.22, 0.004, 0.9, 0.0, 0.0);
        mix.render_note(gz, "pluck", t0 + beat * 2.0, beat * 1.2, *bass + 7, 0.24, -0.18, 0.004, 0.8, 0.0, 0.0);
        let offs = [0.5, 1.5, 2.5, 3.25];
        for (k, &m) in notes.iter().enumerate() {
            let t = t0 + offs[k] * beat + rng.bipolar() * 0.008;
            mix.render_note(gz, "pluck", t, beat * 0.9, m, 0.22, -0.10 + k as f32 * 0.12, 0.003, 0.7, 0.0, 0.0);
        }
        // Relaxed off-beat storyteller clapper / muyu taps.
        mix.render_muyu(t0 + beat * 1.0, 640.0, 0.14, 0.26);
        mix.render_muyu(t0 + beat * 3.0, 560.0, 0.12, 0.26);
        if b % 4 == 3 {
            mix.render_muyu(t0 + beat * 3.5, 720.0, 0.15, 0.24);
        }
    }

    // Cheerful dancing Xiao mixing staccato ornaments with vibrato melodies.
    let xiao_events: &[(f32, f32, i32, f32, &str)] = &[
        (0.0, 0.45, 72, 0.42, "staccato"),
        (0.15, 0.45, 74, 0.40, "staccato"),
        (0.30, 1.20, 76, 0.48, "vibrato"),
        (0.65, 0.90, 74, 0.42, "staccato"),
        (1.0, 1.40, 72, 0.46, "vibrato"),
        (1.5, 0.60, 69, 0.40, "staccato"),
        (1.75, 1.20, 67, 0.44, "vibrato"),
        (2.25, 0.50, 72, 0.40, "staccato"),
        (2.5, 0.50, 76, 0.42, "staccato"),
        (2.75, 1.50, 79, 0.48, "vibrato"),
        (3.4, 0.70, 76, 0.40, "staccato"),
        (3.75, 1.30, 74, 0.45, "vibrato"),
        (4.5, 0.50, 72, 0.40, "staccato"),
        (4.75, 1.50, 76, 0.48, "vibrato"),
        (5.5, 0.60, 79, 0.44, "staccato"),
        (5.75, 1.60, 72, 0.46, "vibrato"),
        (6.6, 0.50, 74, 0.40, "staccato"),
        (6.8, 1.50, 76, 0.46, "vibrato"),
        (7.5, 1.80, 72, 0.45, "vibrato"),
    ];
    for &(b, db, midi, g, grp) in xiao_events {
        let rel = if grp == "staccato" { 0.14 } else { 0.35 };
        mix.render_note(xiao, grp, b * bar, db * beat, midi, g, 0.20, 0.05, rel, 0.0, 0.0);
    }

    // Playful warm Erhu counter-phrase bars 9-14.
    let erhu_lines: &[(f32, f32, i32, f32, f32)] = &[
        (8.2, 1.4, 67, 0.28, -2.0), // G4
        (8.7, 1.2, 69, 0.30, 0.0),  // A4
        (9.1, 1.8, 72, 0.31, -2.0), // C5
        (9.8, 1.5, 74, 0.30, 0.0),  // D5
        (10.5, 1.6, 72, 0.28, 2.0), // C5
        (11.3, 1.5, 69, 0.30, 0.0), // A4
        (12.0, 1.8, 67, 0.29, -2.0), // G4
        (12.8, 1.5, 72, 0.31, 0.0), // C5
        (13.5, 2.0, 69, 0.28, 2.0), // A4
    ];
    for &(b, db, midi, g, glide) in erhu_lines {
        mix.render_note(erhu, "sus", b * bar, db * beat, midi, g, -0.18, 0.09, 0.35, glide, 0.12);
    }

    mix.apply_hall_reverb(0.18);
    mix.fold_and_master(-1.5)
}

/// "Crossing Blades in Bamboo Mist" (~32.5s loop, 118 BPM, 4/4, D minor pentatonic).
/// Punchy taigu war drums, driving Guzheng ostinato, fierce Erhu lead & agile Xiao replies.
fn compose_combat(gz: &mut SampleBank, xiao: &mut SampleBank, erhu: &mut SampleBank) -> (Vec<f32>, Vec<f32>) {
    let beat = 60.0 / 118.0;
    let bar = beat * 4.0;
    let loop_secs = bar * 16.0;
    let mut mix = StereoMix::new(loop_secs);
    let mut rng = Rng::new(2026_0008);

    let ostinato: [(i32, [i32; 4]); 16] = [
        (38, [50, 57, 62, 57]), // Dm
        (38, [50, 55, 60, 55]), // Dm/C
        (41, [53, 57, 62, 57]), // F
        (43, [55, 60, 62, 60]), // G
        (38, [50, 57, 62, 57]),
        (45, [57, 60, 65, 60]), // Am
        (43, [55, 59, 62, 59]), // G
        (45, [57, 62, 64, 62]), // A
        (38, [50, 57, 62, 57]),
        (41, [53, 57, 60, 57]),
        (43, [55, 62, 65, 62]),
        (45, [57, 62, 67, 62]),
        (38, [50, 57, 62, 65]),
        (41, [53, 60, 62, 60]),
        (43, [55, 59, 62, 59]),
        (45, [57, 60, 62, 57]),
    ];
    for (b, (bass, pat)) in ostinato.iter().enumerate() {
        let t0 = b as f32 * bar;
        // Driving taigu war drum groove (82 Hz anchor + 115 Hz syncopation).
        mix.render_taigu(t0, 82.0, 0.52, -0.08, &mut rng);
        mix.render_taigu(t0 + beat * 1.5, 115.0, 0.36, 0.14, &mut rng);
        mix.render_taigu(t0 + beat * 2.0, 82.0, 0.44, -0.06, &mut rng);
        mix.render_taigu(t0 + beat * 3.0, 115.0, 0.38, 0.16, &mut rng);
        if b % 4 == 3 {
            mix.render_taigu(t0 + beat * 3.5, 102.0, 0.34, -0.10, &mut rng);
            mix.render_taigu(t0 + beat * 3.75, 126.0, 0.36, 0.18, &mut rng);
        }
        // Crisp muyu tactical rim accents.
        mix.render_muyu(t0 + beat * 0.5, 590.0, 0.16, 0.28);
        mix.render_muyu(t0 + beat * 2.5, 660.0, 0.15, -0.26);

        // Galloping Guzheng 8th-note foundation.
        mix.render_note(gz, "pluck", t0, beat * 0.9, *bass, 0.28, -0.24, 0.003, 0.45, 0.0, 0.0);
        mix.render_note(gz, "pluck", t0 + beat * 2.0, beat * 0.9, *bass, 0.25, -0.22, 0.003, 0.45, 0.0, 0.0);
        for (k, &m) in pat.iter().enumerate() {
            let t = t0 + (k as f32 + 0.5) * beat;
            mix.render_note(gz, "pluck", t, beat * 0.65, m, 0.22, -0.12 + k as f32 * 0.12, 0.003, 0.38, 0.0, 0.0);
        }
    }

    // Fierce Erhu sus lead with crisp slides.
    let erhu_lead: &[(f32, f32, i32, f32, f32)] = &[
        (0.25, 1.4, 62, 0.34, -2.0), // D4
        (0.75, 0.9, 65, 0.32, 0.0),  // F4
        (1.0, 1.8, 69, 0.35, -2.0),  // A4
        (1.75, 1.0, 67, 0.31, 2.0),  // G4
        (2.25, 1.6, 74, 0.35, -2.0), // D5
        (2.8, 1.2, 72, 0.32, 0.0),   // C5
        (3.25, 1.8, 69, 0.34, 0.0),  // A4
        (8.25, 1.5, 69, 0.35, -2.0), // A4
        (8.8, 1.2, 72, 0.33, 0.0),   // C5
        (9.25, 1.8, 74, 0.37, -2.0), // D5
        (10.0, 1.4, 77, 0.37, -2.0), // F5
        (10.75, 1.2, 74, 0.33, 2.0), // D5
        (11.3, 1.8, 72, 0.32, 0.0),  // C5
        (12.2, 2.2, 74, 0.35, -2.0), // D5
        (13.5, 1.8, 69, 0.32, 2.0),  // A4
    ];
    for &(b, db, midi, g, glide) in erhu_lead {
        mix.render_note(erhu, "sus", b * bar, db * beat, midi, g, -0.16, 0.06, 0.25, glide, 0.09);
    }

    // Agile Xiao staccato + vibrato martial replies bars 4-7 and 14-15.
    let xiao_reply: &[(f32, f32, i32, f32, &str)] = &[
        (4.0, 0.5, 74, 0.44, "staccato"),
        (4.15, 0.5, 72, 0.42, "staccato"),
        (4.35, 1.2, 69, 0.48, "vibrato"),
        (4.8, 0.5, 74, 0.44, "staccato"),
        (5.0, 1.5, 77, 0.50, "vibrato"),
        (5.75, 0.6, 74, 0.42, "staccato"),
        (6.0, 1.6, 72, 0.46, "vibrato"),
        (6.75, 1.8, 69, 0.45, "vibrato"),
        (14.0, 0.5, 77, 0.46, "staccato"),
        (14.2, 0.5, 74, 0.44, "staccato"),
        (14.4, 1.4, 72, 0.48, "vibrato"),
        (15.0, 0.5, 74, 0.46, "staccato"),
        (15.25, 1.8, 69, 0.46, "vibrato"),
    ];
    for &(b, db, midi, g, grp) in xiao_reply {
        let rel = if grp == "staccato" { 0.12 } else { 0.26 };
        mix.render_note(xiao, grp, b * bar, db * beat, midi, g, 0.20, 0.03, rel, 0.0, 0.0);
    }

    mix.apply_hall_reverb(0.19);
    mix.fold_and_master(-1.2)
}

/// "Heavenly Tribulation Showdown" (~27.8s loop, 138 BPM, 4/4, E Phrygian / dramatic minor).
/// Two-phase grandmaster boss theme: Phase 1 builds pressure with daluo war gong, low war-horn
/// fifths, stomping taigu march, relentless Guzheng ostinato, and fierce Erhu. Phase 2 unleashes
/// double-time thunder drums, dramatic Guzheng glissandi, and CC0 forte Suona stacked with Erhu.
fn compose_boss(
    gz: &mut SampleBank,
    xiao: &mut SampleBank,
    erhu: &mut SampleBank,
    suona: &mut SampleBank,
) -> (Vec<f32>, Vec<f32>) {
    let beat = 60.0 / 138.0;
    let bar = beat * 4.0;
    let loop_secs = bar * 16.0;
    let mut mix = StereoMix::new(loop_secs);
    let mut rng = Rng::new(2026_0009);

    // Massive daluo war gongs + bo war cymbals on structural impacts.
    mix.render_daluo(0.0, 76.0, 4.4, 0.48, -0.05, &mut rng);
    mix.render_cymbal(0.0, 1.35, 0.17, 0.24, &mut rng);
    mix.render_daluo(8.0 * bar, 72.0, 4.8, 0.52, 0.05, &mut rng);
    mix.render_cymbal(8.0 * bar, 1.45, 0.20, -0.22, &mut rng);
    mix.render_daluo(12.0 * bar, 82.4, 4.2, 0.46, -0.04, &mut rng);
    mix.render_cymbal(12.0 * bar, 1.25, 0.18, 0.22, &mut rng);

    // Dark imperial war-horn fifth drones swelling every 2 bars across E Phrygian tension.
    let horns: &[(f32, f32)] = &[
        (0.0, 82.41),  // E2
        (2.0, 87.31),  // F2 (Phrygian flat-2 menace)
        (4.0, 65.41),  // C2
        (6.0, 61.74),  // B1
        (8.0, 82.41),  // E2
        (10.0, 87.31), // F2
        (12.0, 65.41), // C2
        (14.0, 61.74), // B1 resolving back into E2
    ];
    for &(b, hz) in horns {
        mix.render_war_horn(b * bar, bar * 1.98, hz, 0.30, 0.0);
    }

    // Relentless E Phrygian Guzheng low war ostinato (8th notes per bar).
    let ostinato: [(i32, [i32; 8]); 16] = [
        (40, [40, 47, 52, 53, 52, 47, 52, 47]), // Em / F tension
        (40, [40, 47, 52, 55, 53, 52, 47, 52]),
        (41, [41, 48, 53, 52, 53, 48, 53, 48]), // F
        (41, [41, 48, 53, 55, 53, 48, 52, 48]),
        (48, [48, 55, 60, 59, 60, 55, 59, 55]), // C
        (48, [48, 55, 60, 62, 60, 55, 59, 55]),
        (47, [47, 54, 59, 60, 59, 54, 59, 52]), // B
        (47, [47, 52, 59, 60, 62, 60, 59, 54]),
        // Phase 2: heavier low-drive war riff
        (40, [40, 52, 47, 53, 52, 47, 55, 53]),
        (40, [40, 52, 47, 52, 53, 52, 47, 55]),
        (41, [41, 53, 48, 52, 53, 48, 55, 53]),
        (41, [41, 53, 48, 53, 55, 53, 52, 48]),
        (48, [48, 60, 55, 59, 60, 55, 62, 60]),
        (45, [45, 57, 52, 55, 57, 52, 59, 57]), // Am push
        (47, [47, 59, 54, 60, 59, 54, 62, 60]), // B
        (47, [47, 59, 52, 59, 60, 59, 55, 53]), // Phrygian plunge back to bar 1
    ];

    // Opening downward Guzheng glissando crash + Phase 2 dramatic sweeps.
    let down_gliss: &[i32] = &[76, 72, 71, 67, 65, 64, 59, 55, 53, 52];
    let up_gliss: &[i32] = &[52, 55, 59, 60, 64, 67, 71, 72, 76];
    gz_gliss(&mut mix, gz, &mut rng, 0.0, down_gliss, beat * 1.1, 0.30, 0.0);
    gz_gliss(&mut mix, gz, &mut rng, 8.0 * bar, up_gliss, beat * 1.0, 0.30, -0.10);
    gz_gliss(&mut mix, gz, &mut rng, 10.0 * bar, down_gliss, beat * 0.9, 0.26, 0.14);
    gz_gliss(&mut mix, gz, &mut rng, 12.0 * bar, up_gliss, beat * 1.0, 0.32, -0.08);
    gz_gliss(&mut mix, gz, &mut rng, 14.0 * bar, down_gliss, beat * 0.9, 0.28, 0.12);

    for (b, (bass, riff)) in ostinato.iter().enumerate() {
        let t0 = b as f32 * bar;
        let phase2 = b >= 8;

        if !phase2 {
            // Phase 1: heavy stomping war-drum march + crisp bangu rim-clacks.
            mix.render_taigu(t0, 64.0, 0.60, -0.06, &mut rng);
            mix.render_taigu(t0 + beat * 1.0, 98.0, 0.36, 0.16, &mut rng);
            mix.render_taigu(t0 + beat * 2.0, 64.0, 0.52, -0.04, &mut rng);
            mix.render_taigu(t0 + beat * 2.5, 98.0, 0.34, 0.12, &mut rng);
            mix.render_taigu(t0 + beat * 3.0, 98.0, 0.40, -0.14, &mut rng);
            mix.render_muyu(t0 + beat * 0.5, 620.0, 0.17, 0.28);
            mix.render_muyu(t0 + beat * 1.5, 710.0, 0.15, -0.26);
            mix.render_muyu(t0 + beat * 3.5, 680.0, 0.17, 0.24);
            // Roaring 16th-note tom fills on bars 4 and 8.
            if b == 3 || b == 7 {
                for s in 0..8 {
                    let f = 82.0 + s as f32 * 8.5;
                    let p = if s % 2 == 0 { -0.22 } else { 0.22 };
                    mix.render_taigu(t0 + beat * (2.0 + s as f32 * 0.25), f, 0.34 + s as f32 * 0.025, p, &mut rng);
                }
                mix.render_cymbal(t0 + beat * 3.5, 0.75, 0.12, 0.18, &mut rng);
            }
        } else {
            // Phase 2: double-time thunder battery.
            mix.render_taigu(t0, 64.0, 0.64, -0.05, &mut rng);
            mix.render_taigu(t0 + beat * 0.5, 106.0, 0.34, 0.18, &mut rng);
            mix.render_taigu(t0 + beat * 1.0, 64.0, 0.50, -0.06, &mut rng);
            mix.render_taigu(t0 + beat * 1.5, 124.0, 0.38, -0.16, &mut rng);
            mix.render_taigu(t0 + beat * 2.0, 64.0, 0.58, -0.04, &mut rng);
            mix.render_taigu(t0 + beat * 2.5, 106.0, 0.36, 0.18, &mut rng);
            mix.render_taigu(t0 + beat * 3.0, 124.0, 0.42, -0.14, &mut rng);
            mix.render_taigu(t0 + beat * 3.5, 106.0, 0.40, 0.16, &mut rng);
            mix.render_muyu(t0 + beat * 0.75, 740.0, 0.16, 0.30);
            mix.render_muyu(t0 + beat * 2.75, 740.0, 0.16, -0.28);
            // Rising bar-16 16th-note thunder roll crashing back into bar 1.
            if b == 15 {
                for s in 0..8 {
                    let f = 76.0 + s as f32 * 9.5;
                    let p = if s % 2 == 0 { -0.24 } else { 0.24 };
                    mix.render_taigu(t0 + beat * (2.0 + s as f32 * 0.25), f, 0.38 + s as f32 * 0.03, p, &mut rng);
                }
                mix.render_cymbal(t0 + beat * 3.25, 0.90, 0.16, -0.16, &mut rng);
            }
        }

        // Driving 8th-note Guzheng ostinato + extra octave bass punches in Phase 2.
        for (k, &m) in riff.iter().enumerate() {
            let t = t0 + k as f32 * (beat * 0.5);
            let vel = if k % 2 == 0 { 0.24 } else { 0.18 };
            let pan = -0.18 + (k as f32 / 7.0) * 0.36;
            mix.render_note(gz, "pluck", t, beat * 0.48, m, vel, pan, 0.002, 0.28, 0.0, 0.0);
        }
        if phase2 {
            mix.render_note(gz, "pluck", t0, beat * 0.95, *bass, 0.30, -0.24, 0.003, 0.40, 0.0, 0.0);
            mix.render_note(gz, "pluck", t0 + beat * 2.0, beat * 0.95, (*bass + 12).min(84), 0.24, 0.20, 0.003, 0.38, 0.0, 0.0);
        }
    }

    // Phase 1 (bars 1-8): fierce Erhu carving the menacing Phrygian motif (E-F-E-B-C-B-G-F-E).
    let erhu_p1: &[(f32, f32, i32, f32, f32)] = &[
        (0.25, 1.8, 64, 0.38, -1.0), // E4
        (0.75, 1.4, 65, 0.40, -1.0), // F4 Phrygian bite
        (1.25, 2.0, 64, 0.38, 1.0),  // E4
        (2.0, 1.5, 71, 0.42, -2.0),  // B4
        (2.5, 1.4, 72, 0.42, -1.0),  // C5
        (3.0, 2.0, 71, 0.40, 1.0),   // B4
        (4.0, 1.5, 67, 0.40, -2.0),  // G4
        (4.5, 1.4, 65, 0.39, 0.0),   // F4
        (5.0, 2.2, 64, 0.40, 1.0),   // E4
        (6.0, 1.4, 71, 0.42, -2.0),  // B4
        (6.5, 1.2, 72, 0.43, 0.0),   // C5
        (7.0, 1.2, 74, 0.44, -2.0),  // D5 climb
        (7.4, 1.6, 76, 0.44, -2.0),  // E5 launch into Phase 2
    ];
    for &(b, db, midi, g, glide) in erhu_p1 {
        mix.render_note(erhu, "sus", b * bar, db * beat, midi, g, -0.16, 0.04, 0.24, glide, 0.08);
    }

    // Phase 2 (bars 9-16): CC0 forte Suona blazing the imperial boss theme (MIDI 74..86),
    // stacked with fierce Erhu harmony and sharp piercing Xiao flourishes.
    let boss_theme: &[(f32, f32, i32, i32, f32)] = &[
        // (start_bar, dur_beats, suona_midi, erhu_midi, glide)
        (8.0, 1.8, 76, 64, -1.0),  // E5 + E4
        (8.5, 1.4, 77, 65, -1.0),  // F5 + F4
        (9.0, 2.0, 76, 64, 1.0),   // E5 + E4
        (9.75, 1.0, 79, 67, 0.0),  // G5 + G4
        (10.0, 1.5, 83, 71, -2.0), // B5 + B4
        (10.5, 1.5, 84, 72, -1.0), // C6 + C5
        (11.0, 2.2, 83, 71, 1.0),  // B5 + B4
        (12.0, 1.5, 79, 67, -2.0), // G5 + G4
        (12.5, 1.5, 77, 65, 0.0),  // F5 + F4
        (13.0, 1.8, 76, 64, 1.0),  // E5 + E4
        (13.75, 1.0, 79, 67, 0.0), // G5 + G4
        (14.0, 1.4, 83, 71, -2.0), // B5 + B4
        (14.5, 1.4, 84, 72, -1.0), // C6 + C5
        (15.0, 1.2, 86, 74, -2.0), // D6 + D5 climax
        (15.4, 1.8, 83, 71, 1.0),  // B5 + B4 plunging to bar 1
    ];
    for &(b, db, s_midi, e_midi, glide) in boss_theme {
        let t = b * bar;
        mix.render_note(suona, "vibrato", t, db * beat, s_midi, 0.25, 0.14, 0.03, 0.18, glide, 0.07);
        mix.render_note(erhu, "sus", t, db * beat, e_midi, 0.36, -0.18, 0.04, 0.22, glide, 0.08);
    }

    // Sharp piercing Xiao flourishes punctuating both phases.
    let xiao_flares: &[(f32, f32, i32, f32, &str)] = &[
        (3.5, 0.45, 76, 0.46, "staccato"),
        (3.75, 0.45, 79, 0.48, "staccato"),
        (7.5, 0.50, 79, 0.48, "staccato"),
        (7.75, 0.50, 83, 0.50, "staccato"),
        (11.5, 0.45, 83, 0.48, "staccato"),
        (11.75, 0.55, 79, 0.50, "vibrato"),
        (15.25, 0.45, 83, 0.48, "staccato"),
        (15.5, 0.65, 76, 0.50, "vibrato"),
    ];
    for &(b, db, midi, g, grp) in xiao_flares {
        let rel = if grp == "staccato" { 0.10 } else { 0.22 };
        mix.render_note(xiao, grp, b * bar, db * beat, midi, g, 0.24, 0.025, rel, 0.0, 0.0);
    }

    mix.apply_hall_reverb(0.24);
    mix.fold_and_master(-1.0)
}

fn write_wav(path: &Path, l: &[f32], r: &[f32]) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec)
        .map_err(|e| format!("WAV create failed ({}): {e}", path.display()))?;
    for (&lv, &rv) in l.iter().zip(r.iter()) {
        w.write_sample((lv.clamp(-1.0, 1.0) * 32767.0) as i16)
            .map_err(|e| e.to_string())?;
        w.write_sample((rv.clamp(-1.0, 1.0) * 32767.0) as i16)
            .map_err(|e| e.to_string())?;
    }
    w.finalize().map_err(|e| e.to_string())
}

fn write_ogg(path: &Path, l: &[f32], r: &[f32]) -> Result<(), String> {
    let file = File::create(path)
        .map_err(|e| format!("OGG create failed ({}): {e}", path.display()))?;
    let writer = BufWriter::new(file);
    let mut enc = VorbisEncoderBuilder::new(
        NonZeroU32::new(SAMPLE_RATE).unwrap(),
        NonZeroU8::new(2).unwrap(),
        writer,
    )
    .map_err(|e| format!("Vorbis builder failed: {e}"))?
    .bitrate_management_strategy(VorbisBitrateManagementStrategy::QualityVbr {
        target_quality: 0.45,
    })
    .build()
    .map_err(|e| format!("Vorbis build failed: {e}"))?;

    let chunk = 4096usize;
    let mut pos = 0usize;
    while pos < l.len() {
        let end = (pos + chunk).min(l.len());
        enc.encode_audio_block([&l[pos..end], &r[pos..end]])
            .map_err(|e| format!("Vorbis encode failed: {e}"))?;
        pos = end;
    }
    enc.finish().map_err(|e| format!("Vorbis finish failed: {e}"))?;
    Ok(())
}

fn dsp_stats(l: &[f32], r: &[f32]) -> (f32, f32, f32, f32) {
    let n = l.len().max(1);
    let mut peak = 0.0_f32;
    let mut sq = 0.0_f64;
    for (&lv, &rv) in l.iter().zip(r.iter()) {
        peak = peak.max(lv.abs()).max(rv.abs());
        sq += (lv as f64) * (lv as f64) + (rv as f64) * (rv as f64);
    }
    let rms = (sq / ((n * 2) as f64)).sqrt() as f32;
    let peak_db = 20.0 * peak.max(1e-6).log10();
    let rms_db = 20.0 * rms.max(1e-6).log10();
    let seam_delta = (l[0] - l[n - 1]).abs().max((r[0] - r[n - 1]).abs());
    let dur_secs = n as f32 / SAMPLE_RATE as f32;
    (dur_secs, peak_db, rms_db, seam_delta)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let all_moods = [
        "title",
        "peaceful",
        "wilderness",
        "sect",
        "dungeon",
        "celestial",
        "inn",
        "combat",
        "boss",
    ];
    let mut moods: Vec<String> = all_moods.iter().map(|s| (*s).to_string()).collect();
    let mut out_dir = PathBuf::from("mods/core/music");
    let mut wav_dir: Option<PathBuf> = None;
    let mut samples_dir = PathBuf::from("art/music_samples");

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--moods" if i + 1 < args.len() => {
                let raw = args[i + 1].trim().to_ascii_lowercase();
                if raw == "all" {
                    moods = all_moods.iter().map(|s| (*s).to_string()).collect();
                } else {
                    moods = raw
                        .split(',')
                        .map(|s| s.trim().to_ascii_lowercase())
                        .filter(|s| !s.is_empty())
                        .collect();
                }
                i += 2;
            }
            "--out-dir" if i + 1 < args.len() => {
                out_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--wav-dir" if i + 1 < args.len() => {
                wav_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--samples-dir" if i + 1 < args.len() => {
                samples_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            other => return Err(format!("Unknown argument: {other}")),
        }
    }

    fs::create_dir_all(&out_dir).map_err(|e| format!("mkdir out-dir failed: {e}"))?;
    if let Some(wd) = &wav_dir {
        fs::create_dir_all(wd).map_err(|e| format!("mkdir wav-dir failed: {e}"))?;
    }

    let xsxb = samples_dir.join("xsxb");
    let erhu_dir = samples_dir.join("erhu");
    println!("Loading CC0 sample banks from {} ...", samples_dir.display());
    let mut gz = load_sfz_bank("guzheng", &xsxb, "guzheng.sfz", "pluck")?;
    let mut xiao = load_sfz_bank("xiao", &xsxb, "xiao.sfz", "")?;
    let mut erhu = load_erhu_bank(&erhu_dir)?;
    let mut suona = load_sfz_bank("suona", &xsxb, "suona-oboe.sfz", "vibrato")?;
    let mut suona_forte: Vec<LoadedRegion> = suona
        .regions
        .iter()
        .filter(|r| r.meta.rel_path.contains("_v3_"))
        .map(|r| LoadedRegion {
            meta: RegionMeta {
                volume_db: 0.0,
                ..r.meta.clone()
            },
            clip: normalize_clip_peak(r.clip.clone(), 0.78),
        })
        .collect();
    if suona_forte.is_empty() {
        suona_forte = suona
            .regions
            .iter()
            .map(|r| LoadedRegion {
                meta: RegionMeta {
                    volume_db: 0.0,
                    ..r.meta.clone()
                },
                clip: normalize_clip_peak(r.clip.clone(), 0.78),
            })
            .collect();
    }
    suona.regions = suona_forte;
    println!(
        "Loaded regions: guzheng={}, xiao={}, erhu={}, suona={}",
        gz.regions.len(),
        xiao.regions.len(),
        erhu.regions.len(),
        suona.regions.len()
    );

    for mood in &moods {
        let (l, r) = match mood.as_str() {
            "title" => compose_title(&mut gz, &mut xiao, &mut erhu),
            "peaceful" => compose_peaceful(&mut gz, &mut xiao),
            "wilderness" => compose_wilderness(&mut gz, &mut xiao, &mut erhu),
            "sect" => compose_sect(&mut gz, &mut xiao, &mut erhu),
            "dungeon" => compose_dungeon(&mut gz, &mut xiao, &mut erhu),
            "celestial" => compose_celestial(&mut gz, &mut xiao, &mut erhu),
            "inn" => compose_inn(&mut gz, &mut xiao, &mut erhu),
            "combat" => compose_combat(&mut gz, &mut xiao, &mut erhu),
            "boss" => compose_boss(&mut gz, &mut xiao, &mut erhu, &mut suona),
            other => {
                return Err(format!(
                    "Unknown mood '{other}' (available: all, {})",
                    all_moods.join(", ")
                ));
            }
        };
        let (dur, peak_db, rms_db, seam) = dsp_stats(&l, &r);
        let ogg_path = out_dir.join(format!("{mood}.ogg"));
        write_ogg(&ogg_path, &l, &r)?;
        let ogg_kb = fs::metadata(&ogg_path).map_or(0, |m| m.len()) / 1024;
        if let Some(wd) = &wav_dir {
            let wav_path = wd.join(format!("{mood}.wav"));
            write_wav(&wav_path, &l, &r)?;
        }
        println!(
            "RENDERED {mood}: dur={dur:.1}s peak={peak_db:.2}dB rms={rms_db:.2}dB seam={seam:.5} ogg={ogg_kb}KB -> {}",
            ogg_path.display()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sfz_and_pitch_parsers_work() {
        let sample_sfz = r#"
// header
<group> // pluck
<region> sample=samples/guzheng/g60.flac pitch_keycenter=60 lokey=58 hikey=62 tune=-9 volume=-1.5
"#;
        let regs = parse_sfz_regions(sample_sfz);
        assert_eq!(regs.len(), 1);
        assert_eq!(regs[0].group, "pluck");
        assert_eq!(regs[0].pitch_keycenter, 60);
        assert_eq!(regs[0].lokey, 58);
        assert_eq!(regs[0].hikey, 62);
        assert!((regs[0].tune_cents + 9.0).abs() < 0.01);
        assert!((regs[0].volume_db + 1.5).abs() < 0.01);

        assert_eq!(parse_pitch_token("d5"), Some(74));
        assert_eq!(parse_pitch_token("ab5"), Some(80));
        assert_eq!(parse_pitch_token("fs4"), Some(66));
        assert_eq!(parse_pitch_token("c4"), Some(60));
    }

    #[test]
    fn cubic_resample_and_loop_seam_fold_cleanly() {
        let wave: Vec<f32> = (0..1024).map(|i| (i as f32 * 0.1).sin()).collect();
        let v = sample_hermite(&wave, 12.5);
        let expected = (12.5_f32 * 0.1).sin();
        assert!((v - expected).abs() < 0.01);

        let mut mix = StereoMix::new(1.0);
        for i in 0..mix.l.len() {
            let s = (i as f32 * 0.002).sin() * 0.25;
            mix.l[i] = s;
            mix.r[i] = s;
        }
        let (l, r) = mix.fold_and_master(-1.5);
        assert_eq!(l.len(), mix.loop_frames);
        let (_, peak_db, _, seam) = dsp_stats(&l, &r);
        assert!((-1.6..=-1.4).contains(&peak_db));
        assert!(seam < 0.12, "seam jump too large: {seam}");
    }

    #[test]
    fn percussion_and_bell_helpers_render_clean_waveforms() {
        let mut mix = StereoMix::new(3.0);
        let mut rng = Rng::new(42);
        mix.render_taigu(0.05, 82.0, 0.5, -0.1, &mut rng);
        mix.render_muyu(0.65, 560.0, 0.3, 0.2);
        mix.render_bell(0.95, 164.81, 1.5, 0.3, 0.0);
        mix.render_daluo(1.10, 76.0, 1.5, 0.4, -0.05, &mut rng);
        mix.render_cymbal(1.40, 0.8, 0.2, 0.2, &mut rng);
        mix.render_war_horn(1.60, 1.1, 82.41, 0.3, 0.0);

        let mut max_abs = 0.0_f32;
        for (&lv, &rv) in mix.l.iter().zip(mix.r.iter()) {
            assert!(lv.is_finite() && rv.is_finite());
            max_abs = max_abs.max(lv.abs()).max(rv.abs());
        }
        assert!(max_abs > 0.1 && max_abs < 2.0, "unexpected peak: {max_abs}");
    }
}
