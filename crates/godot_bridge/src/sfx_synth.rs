//! Zero-asset 32 kHz Stereo Physical-Modeling SFX & Living Ambience Synthesizer.
//!
//! Inspired by *Caves of Qud* (crisp readable systemic impacts & elemental contrast),
//! *Amazing Cultivation Simulator* (bronze temple bells, singing bowls, serene *guqin* UI),
//! *Wandering Sword* (crisp steel parries, silk *qinggong* dashes, layered martial blows),
//! *Tale of Immortal* (thunderous breakthrough ascensions, celestial *bianqing* blooms),
//! and *Dwarf Fortress* (organic multi-variant foley & living world ambience).
//!
//! Pure deterministic Rust `f32` DSP with zero external crates and zero imports from `sim_core`.

use std::f32::consts::{PI, TAU};

pub const SFX_SAMPLE_RATE: u32 = 32_000;

#[derive(Clone, Copy)]
struct LcgRng(u64);

impl LcgRng {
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

    fn next_bipolar(&mut self) -> f32 {
        let v = (self.next_u32() as f64) / (u32::MAX as f64);
        (v * 2.0 - 1.0) as f32
    }

    fn next_unit(&mut self) -> f32 {
        ((self.next_u32() as f64) / (u32::MAX as f64)) as f32
    }
}

fn fnv1a_seed(cue: &str, variant: u32) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in cue.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h ^= (variant as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn set_lowpass(&mut self, fc: f32, q: f32) {
        let sr = SFX_SAMPLE_RATE as f32;
        let w0 = TAU * fc.clamp(30.0, sr * 0.44) / sr;
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.25));
        let a0 = 1.0 + alpha;
        self.b0 = (1.0 - cos_w) * 0.5 / a0;
        self.b1 = (1.0 - cos_w) / a0;
        self.b2 = self.b0;
        self.a1 = -2.0 * cos_w / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn set_highpass(&mut self, fc: f32, q: f32) {
        let sr = SFX_SAMPLE_RATE as f32;
        let w0 = TAU * fc.clamp(30.0, sr * 0.44) / sr;
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.25));
        let a0 = 1.0 + alpha;
        self.b0 = (1.0 + cos_w) * 0.5 / a0;
        self.b1 = -(1.0 + cos_w) / a0;
        self.b2 = self.b0;
        self.a1 = -2.0 * cos_w / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn set_bandpass(&mut self, fc: f32, q: f32) {
        let sr = SFX_SAMPLE_RATE as f32;
        let w0 = TAU * fc.clamp(30.0, sr * 0.44) / sr;
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.3));
        let a0 = 1.0 + alpha;
        self.b0 = alpha / a0;
        self.b1 = 0.0;
        self.b2 = -alpha / a0;
        self.a1 = -2.0 * cos_w / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

struct StereoBuf {
    l: Vec<f32>,
    r: Vec<f32>,
}

impl StereoBuf {
    fn new(dur_sec: f32) -> Self {
        let frames = ((dur_sec.max(0.05)) * SFX_SAMPLE_RATE as f32).round() as usize;
        Self {
            l: vec![0.0; frames],
            r: vec![0.0; frames],
        }
    }

    fn frames(&self) -> usize {
        self.l.len()
    }

    fn mix_mono_panned(&mut self, start_sec: f32, samples: &[f32], gain: f32, pan: f32) {
        let start = (start_sec.max(0.0) * SFX_SAMPLE_RATE as f32) as usize;
        if start >= self.l.len() {
            return;
        }
        let ang = (pan.clamp(-1.0, 1.0) * 0.5 + 0.5) * (PI * 0.5);
        let gl = ang.cos() * gain;
        let gr = ang.sin() * gain;
        let end = self.l.len().min(start + samples.len());
        for (i, &s) in samples[..(end - start)].iter().enumerate() {
            let idx = start + i;
            self.l[idx] += s * gl;
            self.r[idx] += s * gr;
        }
    }

    /// Short 2-tap stereo early-reflection room with low-pass damping so SFX sit naturally
    /// alongside the 32 kHz stereo soundtrack.
    fn apply_micro_room(&mut self, wet: f32, delay_l_ms: f32, delay_r_ms: f32, feedback: f32, damp: f32) {
        let n = self.l.len();
        if n < 32 || wet <= 0.001 {
            return;
        }
        let sr_ms = SFX_SAMPLE_RATE as f32 * 0.001;
        let dl = ((delay_l_ms * sr_ms) as usize).clamp(16, n.saturating_sub(1).max(16));
        let dr = ((delay_r_ms * sr_ms) as usize).clamp(16, n.saturating_sub(1).max(16));
        let mut buf_l = vec![0.0f32; dl];
        let mut buf_r = vec![0.0f32; dr];
        let mut pl = 0usize;
        let mut pr = 0usize;
        let mut lp_l = 0.0f32;
        let mut lp_r = 0.0f32;
        let fb = feedback.clamp(0.0, 0.72);
        let d = damp.clamp(0.05, 0.85);
        for i in 0..n {
            let in_l = self.l[i];
            let in_r = self.r[i];
            let tap_l = buf_l[pl];
            let tap_r = buf_r[pr];
            lp_l += (tap_l - lp_l) * d;
            lp_r += (tap_r - lp_r) * d;
            buf_l[pl] = in_l + lp_r * fb;
            buf_r[pr] = in_r + lp_l * fb;
            pl = (pl + 1) % dl;
            pr = (pr + 1) % dr;
            self.l[i] = in_l + lp_l * wet;
            self.r[i] = in_r + lp_r * wet;
        }
    }

    /// Constant-power stereo balance + subtle Haas offset while keeping both ears audible.
    fn apply_spatial_pan(&mut self, pan_pct: i32) {
        let p = (pan_pct.clamp(-65, 65) as f32) / 100.0;
        if p.abs() < 0.01 {
            return;
        }
        let ang = (p * 0.5 + 0.5) * (PI * 0.5);
        // Normalize center to 1.0 instead of 0.707 so panned and centered cues match loudness.
        let gl = ang.cos() * std::f32::consts::SQRT_2;
        let gr = ang.sin() * std::f32::consts::SQRT_2;
        let n = self.l.len();
        let shift = ((p.abs() * 0.00045) * SFX_SAMPLE_RATE as f32).round() as usize;
        let orig_l = self.l.clone();
        let orig_r = self.r.clone();
        for i in 0..n {
            let sl = if p > 0.0 && i >= shift {
                orig_l[i - shift]
            } else if p > 0.0 {
                0.0
            } else {
                orig_l[i]
            };
            let sr = if p < 0.0 && i >= shift {
                orig_r[i - shift]
            } else if p < 0.0 {
                0.0
            } else {
                orig_r[i]
            };
            self.l[i] = sl * gl;
            self.r[i] = sr * gr;
        }
    }

    fn finalize_pcm(mut self, target_peak: f32) -> Vec<u8> {
        let n = self.l.len();
        let sr = SFX_SAMPLE_RATE as f32;
        let attack_n = ((0.002 * sr) as usize).max(4).min(n / 4);
        let release_n = ((0.008 * sr) as usize).max(16).min(n / 3);
        let mut xl = 0.0f32;
        let mut yl = 0.0f32;
        let mut xr = 0.0f32;
        let mut yr = 0.0f32;
        let mut peak = 0.0001f32;
        for i in 0..n {
            let dl = self.l[i] - xl + 0.995 * yl;
            xl = self.l[i];
            yl = dl;
            let dr = self.r[i] - xr + 0.995 * yr;
            xr = self.r[i];
            yr = dr;
            let a_env = if i < attack_n {
                i as f32 / attack_n as f32
            } else {
                1.0
            };
            let r_env = if i >= n - release_n {
                let rem = (n - 1 - i) as f32 / release_n.max(1) as f32;
                rem * rem
            } else {
                1.0
            };
            let env = a_env * r_env;
            let sl = (dl * env).tanh();
            let sr_s = (dr * env).tanh();
            self.l[i] = sl;
            self.r[i] = sr_s;
            peak = peak.max(sl.abs()).max(sr_s.abs());
        }
        let max_allowed = target_peak.clamp(0.15, 0.88);
        let gain = if peak > 0.0005 {
            (max_allowed / peak).min(2.6)
        } else {
            1.0
        };
        let mut out = Vec::with_capacity(n * 4);
        for i in 0..n {
            let sl = (self.l[i] * gain).clamp(-0.95, 0.95);
            let sr_s = (self.r[i] * gain).clamp(-0.95, 0.95);
            let il = (sl * 32767.0).round() as i16;
            let ir = (sr_s * 32767.0).round() as i16;
            out.extend_from_slice(&il.to_le_bytes());
            out.extend_from_slice(&ir.to_le_bytes());
        }
        out
    }
}

/// Modal strike: sums damped inharmonic sinusoidal partials with an optional short pitch drop.
fn add_modal_strike(
    dst: &mut [f32],
    start_sec: f32,
    modes: &[(f32, f32, f32)],
    glide_ratio: f32,
    glide_rate: f32,
    gain: f32,
) {
    let sr = SFX_SAMPLE_RATE as f32;
    let start = (start_sec.max(0.0) * sr) as usize;
    if start >= dst.len() {
        return;
    }
    let mut phases = vec![0.0f32; modes.len()];
    let max_i = dst.len() - start;
    for i in 0..max_i {
        let t = i as f32 / sr;
        let atk = (t * 420.0).min(1.0);
        let pitch_mult = 1.0 + glide_ratio * (-t * glide_rate).exp();
        let mut s = 0.0f32;
        for (mi, &(freq, amp, decay)) in modes.iter().enumerate() {
            let env = (-t * decay).exp();
            if env < 0.0004 {
                continue;
            }
            phases[mi] += TAU * freq * pitch_mult / sr;
            s += phases[mi].sin() * amp * env;
        }
        dst[start + i] += s * atk * gain;
    }
}

/// Swept filtered noise burst (updated every 16 samples for silky whooshes, flames, splashes).
#[allow(clippy::too_many_arguments)]
fn synth_swept_noise(
    rng: &mut LcgRng,
    dur_sec: f32,
    mode: u8, // 0=LP, 1=HP, 2=BP
    fc_start: f32,
    fc_end: f32,
    q: f32,
    atk_sec: f32,
    decay_pow: f32,
) -> Vec<f32> {
    let sr = SFX_SAMPLE_RATE as f32;
    let n = ((dur_sec.max(0.02)) * sr) as usize;
    let mut out = vec![0.0f32; n];
    let mut bq = Biquad::default();
    let atk_n = (atk_sec * sr).max(4.0);
    for (i, sample) in out.iter_mut().enumerate() {
        if i % 16 == 0 {
            let u = i as f32 / n.max(1) as f32;
            let fc = fc_start * (fc_end / fc_start.max(20.0)).powf(u);
            match mode {
                0 => bq.set_lowpass(fc, q),
                1 => bq.set_highpass(fc, q),
                _ => bq.set_bandpass(fc, q),
            }
        }
        let u = i as f32 / n.max(1) as f32;
        let atk = (i as f32 / atk_n).min(1.0);
        let env = atk * (1.0 - u).max(0.0).powf(decay_pow);
        *sample = bq.tick(rng.next_bipolar()) * env;
    }
    out
}

/// Fractional-delay Karplus-Strong string voice for guqin/guzheng harmonic plucks.
fn synth_pluck(rng: &mut LcgRng, freq: f32, dur_sec: f32, brightness: f32, decay: f32) -> Vec<f32> {
    let sr = SFX_SAMPLE_RATE as f32;
    let n = ((dur_sec.max(0.06)) * sr) as usize;
    let period_f = (sr / freq.max(55.0)).max(6.0);
    let buf_len = period_f.ceil() as usize + 4;
    let mut buf = vec![0.0f32; buf_len];
    let fill_n = (period_f.round() as usize).clamp(4, buf_len - 2);
    let mut lp1 = 0.0f32;
    let mut lp2 = 0.0f32;
    for (i, slot) in buf.iter_mut().enumerate().take(fill_n) {
        let u = i as f32 / fill_n as f32;
        let tri = 2.0 * (2.0 * u - 1.0).abs() - 1.0;
        let ex = tri * (1.0 - brightness) + rng.next_bipolar() * brightness;
        lp1 += (ex - lp1) * (0.28 + brightness * 0.42);
        lp2 += (lp1 - lp2) * 0.45;
        *slot = lp2;
    }
    let delay_f = (period_f - 0.5).max(3.0);
    let mut w = 0usize;
    let mut prev = 0.0f32;
    let mut body = 0.0f32;
    let mut out = vec![0.0f32; n];
    let atk_n = (0.005 * sr).max(2.0);
    let tail_n = (0.035 * sr).max(8.0);
    for (i, sample) in out.iter_mut().enumerate() {
        let rpos = (w as f32 - delay_f).rem_euclid(buf_len as f32);
        let i0 = (rpos.floor() as usize) % buf_len;
        let i1 = (i0 + 1) % buf_len;
        let frac = rpos - rpos.floor();
        let cur = buf[i0] * (1.0 - frac) + buf[i1] * frac;
        let filt = 0.5 * (cur + prev) * decay;
        prev = cur;
        buf[w] = filt;
        w = (w + 1) % buf_len;
        body += (cur - body) * 0.42;
        let atk = (i as f32 / atk_n).min(1.0);
        let rel = ((n - i) as f32 / tail_n).min(1.0);
        *sample = body * atk * rel;
    }
    out
}

fn add_sub_boom(dst: &mut [f32], start_sec: f32, f_start: f32, f_end: f32, dur_sec: f32, gain: f32) {
    let sr = SFX_SAMPLE_RATE as f32;
    let start = (start_sec.max(0.0) * sr) as usize;
    let len = (dur_sec * sr) as usize;
    let end = dst.len().min(start + len);
    let mut phase = 0.0f32;
    for (i, sample) in dst.iter_mut().enumerate().take(end).skip(start) {
        let u = (i - start) as f32 / len.max(1) as f32;
        let f = f_start * (f_end / f_start.max(20.0)).powf(u.sqrt());
        phase += TAU * f / sr;
        let atk = ((i - start) as f32 / (0.004 * sr)).min(1.0);
        let env = atk * (1.0 - u).powf(2.1);
        *sample += phase.sin() * env * gain;
    }
}

pub fn sfx_variant_count(cue: &str) -> u32 {
    match cue {
        "step" | "step_stone" | "step_wood" | "step_water" | "step_grass" | "step_snow"
        | "ui_click" | "coin" | "pickup" | "craft" | "hit" | "blade_slash" | "parry"
        | "jar_shatter" | "storyteller_clapper" | "stool_crash"
        | "core_condense" | "biguan_chime" | "reverse_qi_surge"
        | "face_glance" | "mask_shatter" | "blood_oath_bell"
        | "weiqi_stone_clack" | "guqin_moonlight_chord" | "festival_lantern_chime" => 3,
        "ui_open" | "scroll_read" | "door" | "potion" | "crit" | "technique" | "meditate"
        | "tribulation" | "auction_gavel" | "array_hum" | "vfx_sword_crescent"
        | "vfx_jagged_lightning" | "vfx_flame_wave" | "vfx_frost_lance" | "vfx_lotus_bloom"
        | "vfx_blood_slash" | "vfx_ink_seal" | "vfx_phantom_dash" | "vfx_void_shockwave"
        | "vfx_earth_crack" | "impact_door" | "impact_wall" | "impact_water" | "impact_fire"
        | "stance_shift" | "parry_ring" | "ink_finisher" => 2,
        _ => 1,
    }
}

#[cfg(test)]
const ALL_CUES: [&str; 65] = [
    // Footsteps (6)
    "step",
    "step_stone",
    "step_wood",
    "step_water",
    "step_grass",
    "step_snow",
    // UI & World (11)
    "ui_click",
    "ui_open",
    "scroll_read",
    "coin",
    "pickup",
    "craft",
    "door",
    "potion",
    "auction_gavel",
    "array_hum",
    "quest_chime",
    // Combat (8)
    "hit",
    "blade_slash",
    "crit",
    "parry",
    "technique",
    "death_gong",
    "gong_alarm",
    "danger",
    // Cultivation & Tribulation (3)
    "meditate",
    "breakthrough",
    "tribulation",
    // Custom Dao Forge Motifs + World Impacts (14)
    "vfx_sword_crescent",
    "vfx_jagged_lightning",
    "vfx_flame_wave",
    "vfx_frost_lance",
    "vfx_lotus_bloom",
    "vfx_blood_slash",
    "vfx_ink_seal",
    "vfx_phantom_dash",
    "vfx_void_shockwave",
    "vfx_earth_crack",
    "impact_door",
    "impact_wall",
    "impact_water",
    "impact_fire",
    // Living-World Stereo Ambient Accents (8)
    "acc_temple_bell",
    "acc_bamboo_chime",
    "acc_crane_call",
    "acc_night_owl",
    "acc_cavern_drip",
    "acc_celestial_chime",
    "acc_distant_thunder",
    "acc_hearth_crackle",
    // Phase 1 Martial Choreography (3)
    "stance_shift",
    "parry_ring",
    "ink_finisher",
    // Phase 2 Rainy Inn & Storyteller (3)
    "jar_shatter",
    "storyteller_clapper",
    "stool_crash",
    // Phase 3 Authentic Cultivation Rituals (3)
    "core_condense",
    "biguan_chime",
    "reverse_qi_surge",
    // Phase 4 En-Chou, Face & Weijunzi (3)
    "face_glance",
    "mask_shatter",
    "blood_oath_bell",
    // Phase 5 Wulin Dahui, Four Arts & Festivals (3)
    "weiqi_stone_clack",
    "guqin_moonlight_chord",
    "festival_lantern_chime",
];

#[cfg(test)]
pub fn all_sfx_cues() -> &'static [&'static str] {
    &ALL_CUES
}

pub fn render_sfx_pcm(cue: &str, variant: u32, pan_pct: i32) -> Vec<u8> {
    let v = variant % sfx_variant_count(cue).max(1);
    let mut rng = LcgRng::new(fnv1a_seed(cue, v));
    let pitch = 1.0 + (rng.next_unit() - 0.5) * 0.08 + (v as f32 - 1.0) * 0.025;
    let target_peak: f32;

    let mut stereo = match cue {
        // ---------------------------------------------------------------------
        // Footsteps (multi-variant, tactile, low fatigue)
        // ---------------------------------------------------------------------
        "step" => {
            target_peak = 0.56;
            let mut sb = StereoBuf::new(0.11);
            let mut m = vec![0.0f32; sb.frames()];
            add_sub_boom(&mut m, 0.0, 125.0 * pitch, 58.0, 0.065, 0.55);
            let grit = synth_swept_noise(&mut rng, 0.075, 2, 720.0 * pitch, 310.0, 1.4, 0.005, 2.2);
            sb.mix_mono_panned(0.0, &m, 0.75, 0.0);
            sb.mix_mono_panned(0.004, &grit, 0.52, (rng.next_unit() - 0.5) * 0.25);
            sb.apply_micro_room(0.08, 13.0, 19.0, 0.20, 0.45);
            sb
        }
        "step_stone" => {
            target_peak = 0.58;
            let mut sb = StereoBuf::new(0.10);
            let mut m = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut m,
                0.0,
                &[(340.0 * pitch, 0.50, 48.0), (880.0 * pitch, 0.35, 62.0), (1650.0, 0.18, 90.0)],
                0.28,
                38.0,
                0.52,
            );
            let tap = synth_swept_noise(&mut rng, 0.04, 2, 1650.0 * pitch, 920.0, 2.1, 0.002, 2.6);
            sb.mix_mono_panned(0.0, &m, 0.72, 0.0);
            sb.mix_mono_panned(0.012, &tap, 0.45, (rng.next_unit() - 0.5) * 0.18);
            sb.apply_micro_room(0.16, 17.0, 23.0, 0.30, 0.52);
            sb
        }
        "step_wood" => {
            target_peak = 0.60;
            let mut sb = StereoBuf::new(0.12);
            let mut m = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut m,
                0.0,
                &[(148.0 * pitch, 0.62, 30.0), (295.0 * pitch, 0.42, 36.0), (540.0 * pitch, 0.22, 52.0)],
                0.15,
                25.0,
                0.65,
            );
            let creak = synth_swept_noise(&mut rng, 0.045, 2, 620.0, 410.0, 2.4, 0.003, 2.4);
            sb.mix_mono_panned(0.0, &m, 0.80, 0.0);
            sb.mix_mono_panned(0.005, &creak, 0.25, 0.1);
            sb.apply_micro_room(0.14, 15.0, 21.0, 0.28, 0.40);
            sb
        }
        "step_water" => {
            target_peak = 0.60;
            let mut sb = StereoBuf::new(0.18);
            let splash = synth_swept_noise(&mut rng, 0.14, 2, 1350.0 * pitch, 460.0, 1.1, 0.006, 1.8);
            let mut drop = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut drop,
                0.042 + rng.next_unit() * 0.025,
                &[(680.0 * pitch, 0.45, 38.0), (1120.0 * pitch, 0.22, 55.0)],
                -0.36,
                22.0,
                0.42,
            );
            sb.mix_mono_panned(0.0, &splash, 0.72, -0.1);
            sb.mix_mono_panned(0.0, &drop, 0.55, 0.18);
            sb.apply_micro_room(0.18, 22.0, 31.0, 0.26, 0.50);
            sb
        }
        "step_grass" => {
            target_peak = 0.50;
            let mut sb = StereoBuf::new(0.14);
            let sw1 = synth_swept_noise(&mut rng, 0.095, 2, 2400.0 * pitch, 1100.0, 1.2, 0.012, 1.7);
            let sw2 = synth_swept_noise(&mut rng, 0.085, 1, 1800.0 * pitch, 950.0, 0.9, 0.018, 2.0);
            sb.mix_mono_panned(0.0, &sw1, 0.62, -0.18);
            sb.mix_mono_panned(0.022, &sw2, 0.45, 0.18);
            sb
        }
        "step_snow" => {
            target_peak = 0.54;
            let mut sb = StereoBuf::new(0.15);
            for k in 0..3 {
                let st = k as f32 * 0.022 + rng.next_unit() * 0.008;
                let cr = synth_swept_noise(
                    &mut rng,
                    0.055,
                    2,
                    2200.0 * pitch + k as f32 * 380.0,
                    900.0,
                    1.8,
                    0.003,
                    2.8,
                );
                sb.mix_mono_panned(st, &cr, 0.58 - k as f32 * 0.12, (k as f32 - 1.0) * 0.22);
            }
            sb.apply_micro_room(0.08, 16.0, 22.0, 0.18, 0.55);
            sb
        }

        // ---------------------------------------------------------------------
        // UI & World Foley
        // ---------------------------------------------------------------------
        "ui_click" => {
            // Crisp rosewood / bamboo slip clack (tactile, zero harsh sine beep)
            target_peak = 0.54;
            let mut sb = StereoBuf::new(0.075);
            let mut m = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut m,
                0.0,
                &[(640.0 * pitch, 0.55, 78.0), (1420.0 * pitch, 0.42, 95.0), (2620.0, 0.16, 130.0)],
                0.18,
                60.0,
                0.68,
            );
            sb.mix_mono_panned(0.0, &m, 0.85, 0.0);
            sb.apply_micro_room(0.06, 9.0, 14.0, 0.16, 0.48);
            sb
        }
        "ui_open" => {
            target_peak = 0.60;
            let mut sb = StereoBuf::new(0.42);
            let paper = synth_swept_noise(&mut rng, 0.14, 2, 1900.0, 880.0, 1.3, 0.014, 1.9);
            let q1 = synth_pluck(&mut rng, 587.33 * (1.0 + (v as f32) * 0.002), 0.34, 0.24, 0.9958);
            let q2 = synth_pluck(&mut rng, 880.0, 0.32, 0.22, 0.9962);
            sb.mix_mono_panned(0.0, &paper, 0.28, -0.25);
            sb.mix_mono_panned(0.015, &q1, 0.52, -0.18);
            sb.mix_mono_panned(0.065, &q2, 0.48, 0.22);
            sb.apply_micro_room(0.18, 22.0, 31.0, 0.32, 0.48);
            sb
        }
        "scroll_read" => {
            target_peak = 0.58;
            let mut sb = StereoBuf::new(0.50);
            let unfurl = synth_swept_noise(&mut rng, 0.22, 2, 2200.0, 960.0, 1.1, 0.025, 1.4);
            let n1 = synth_pluck(&mut rng, 440.0, 0.40, 0.20, 0.9965);
            let n2 = synth_pluck(&mut rng, 659.25, 0.42, 0.20, 0.9968);
            sb.mix_mono_panned(0.0, &unfurl, 0.34, -0.32);
            sb.mix_mono_panned(0.04, &n1, 0.48, -0.20);
            sb.mix_mono_panned(0.12, &n2, 0.46, 0.24);
            sb.apply_micro_room(0.20, 24.0, 35.0, 0.34, 0.45);
            sb
        }
        "coin" => {
            // 4 staggered copper cash-coin modal clinks in stereo
            target_peak = 0.64;
            let mut sb = StereoBuf::new(0.32);
            let mut ml = vec![0.0f32; sb.frames()];
            let mut mr = vec![0.0f32; sb.frames()];
            let offsets = [0.0f32, 0.036, 0.072, 0.112];
            for (k, &off) in offsets.iter().enumerate() {
                let fp = 2480.0 * pitch * (1.0 + (k as f32) * 0.09 + (rng.next_unit() - 0.5) * 0.06);
                let dst = if k % 2 == 0 { &mut ml } else { &mut mr };
                add_modal_strike(
                    dst,
                    off + rng.next_unit() * 0.008,
                    &[(fp, 0.42, 28.0), (fp * 1.47, 0.28, 36.0), (fp * 2.31, 0.18, 48.0)],
                    0.0,
                    1.0,
                    0.46 - k as f32 * 0.06,
                );
            }
            sb.mix_mono_panned(0.0, &ml, 0.85, -0.28);
            sb.mix_mono_panned(0.0, &mr, 0.85, 0.28);
            sb.apply_micro_room(0.16, 16.0, 24.0, 0.30, 0.55);
            sb
        }
        "pickup" => {
            target_peak = 0.58;
            let mut sb = StereoBuf::new(0.24);
            let rustle = synth_swept_noise(&mut rng, 0.09, 2, 1650.0, 780.0, 1.3, 0.008, 2.1);
            let mut jade = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut jade,
                0.03,
                &[(784.0 * pitch, 0.46, 22.0), (1174.66 * pitch, 0.36, 26.0), (2350.0, 0.14, 42.0)],
                0.0,
                1.0,
                0.50,
            );
            sb.mix_mono_panned(0.0, &rustle, 0.36, -0.18);
            sb.mix_mono_panned(0.0, &jade, 0.68, 0.16);
            sb.apply_micro_room(0.16, 18.0, 26.0, 0.28, 0.52);
            sb
        }
        "craft" => {
            // Anvil steel ring + hammer impact + brief quench steam hiss
            target_peak = 0.72;
            let mut sb = StereoBuf::new(0.46);
            let mut m = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut m,
                0.0,
                &[
                    (890.0 * pitch, 0.48, 12.0),
                    (1385.0 * pitch, 0.38, 16.0),
                    (2420.0 * pitch, 0.28, 24.0),
                    (3690.0, 0.14, 38.0),
                ],
                0.04,
                30.0,
                0.62,
            );
            add_sub_boom(&mut m, 0.0, 220.0, 92.0, 0.08, 0.42);
            let steam = synth_swept_noise(&mut rng, 0.24, 1, 2600.0, 1400.0, 0.8, 0.02, 2.2);
            sb.mix_mono_panned(0.0, &m, 0.82, -0.12);
            sb.mix_mono_panned(0.10, &steam, 0.28, 0.24);
            sb.apply_micro_room(0.24, 24.0, 34.0, 0.38, 0.46);
            sb
        }
        "door" => {
            target_peak = 0.66;
            let mut sb = StereoBuf::new(0.30);
            let mut m = vec![0.0f32; sb.frames()];
            // Latch click
            add_modal_strike(&mut m, 0.0, &[(920.0 * pitch, 0.42, 70.0), (2100.0, 0.22, 95.0)], 0.1, 45.0, 0.46);
            // Wood groan + frame thump
            add_modal_strike(&mut m, 0.055, &[(118.0 * pitch, 0.62, 18.0), (242.0 * pitch, 0.35, 24.0)], 0.18, 20.0, 0.58);
            let groan = synth_swept_noise(&mut rng, 0.17, 2, 410.0 * pitch, 245.0, 5.2, 0.02, 1.4);
            sb.mix_mono_panned(0.0, &m, 0.82, 0.0);
            sb.mix_mono_panned(0.035, &groan, 0.42, -0.15);
            sb.apply_micro_room(0.18, 19.0, 29.0, 0.32, 0.38);
            sb
        }
        "potion" => {
            target_peak = 0.62;
            let mut sb = StereoBuf::new(0.38);
            let mut m = vec![0.0f32; sb.frames()];
            // Stopper pop
            add_modal_strike(&mut m, 0.0, &[(420.0, 0.48, 55.0)], -0.45, 42.0, 0.42);
            // 3 resonant glugs
            for k in 0..3 {
                let st = 0.055 + k as f32 * 0.068;
                let base = (310.0 + k as f32 * 65.0) * pitch;
                add_modal_strike(&mut m, st, &[(base, 0.48, 26.0), (base * 1.9, 0.18, 34.0)], -0.42, 24.0, 0.48);
            }
            // Qi warmth sparkle
            let qi = synth_pluck(&mut rng, 1174.66, 0.24, 0.12, 0.9965);
            sb.mix_mono_panned(0.0, &m, 0.78, -0.1);
            sb.mix_mono_panned(0.15, &qi, 0.32, 0.25);
            sb.apply_micro_room(0.16, 18.0, 26.0, 0.30, 0.50);
            sb
        }
        "auction_gavel" => {
            // Double wooden gavel strike + subtle brass bell ping
            target_peak = 0.74;
            let mut sb = StereoBuf::new(0.46);
            let mut m = vec![0.0f32; sb.frames()];
            for &st in &[0.0f32, 0.145] {
                add_modal_strike(
                    &mut m,
                    st,
                    &[(210.0 * pitch, 0.65, 34.0), (540.0 * pitch, 0.45, 44.0), (1180.0, 0.22, 68.0)],
                    0.22,
                    48.0,
                    0.78,
                );
            }
            add_modal_strike(&mut m, 0.15, &[(1567.98, 0.22, 9.5), (3136.0, 0.10, 14.0)], 0.0, 1.0, 0.32);
            sb.mix_mono_panned(0.0, &m, 0.85, 0.0);
            sb.apply_micro_room(0.28, 32.0, 44.0, 0.40, 0.42);
            sb
        }
        "array_hum" => {
            // Ascending jade teleport-array chord + resonant crystalline sweep
            target_peak = 0.66;
            let mut sb = StereoBuf::new(0.95);
            let mut m = vec![0.0f32; sb.frames()];
            for (k, &f) in [293.66f32, 440.0, 587.33, 659.25].iter().enumerate() {
                add_modal_strike(
                    &mut m,
                    k as f32 * 0.07,
                    &[(f, 0.36, 3.6), (f * 2.0, 0.14, 5.2)],
                    -0.02,
                    4.0,
                    0.42,
                );
            }
            let air = synth_swept_noise(&mut rng, 0.72, 2, 380.0, 1650.0, 4.5, 0.14, 1.4);
            sb.mix_mono_panned(0.0, &m, 0.72, 0.0);
            sb.mix_mono_panned(0.02, &air, 0.28, 0.20);
            sb.apply_micro_room(0.36, 38.0, 52.0, 0.50, 0.48);
            sb
        }
        "quest_chime" => {
            // Triumphant D5-F#5-A5-D6 guzheng & bianqing resolution
            target_peak = 0.72;
            let mut sb = StereoBuf::new(1.10);
            let notes = [587.33f32, 739.99, 880.0, 1174.66];
            for (k, &f) in notes.iter().enumerate() {
                let p = synth_pluck(&mut rng, f, 0.85, 0.22, 0.9978);
                let pan = -0.35 + k as f32 * 0.24;
                sb.mix_mono_panned(k as f32 * 0.075, &p, 0.48, pan);
            }
            let mut bell = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut bell,
                0.22,
                &[(1174.66, 0.34, 4.0), (2349.3, 0.14, 6.5)],
                0.0,
                1.0,
                0.42,
            );
            sb.mix_mono_panned(0.0, &bell, 0.65, 0.12);
            sb.apply_micro_room(0.32, 34.0, 46.0, 0.46, 0.48);
            sb
        }

        // ---------------------------------------------------------------------
        // Combat Foley (crisp punch, zero harsh square waves)
        // ---------------------------------------------------------------------
        "hit" => {
            target_peak = 0.78;
            let mut sb = StereoBuf::new(0.19);
            let mut m = vec![0.0f32; sb.frames()];
            add_sub_boom(&mut m, 0.0, 165.0 * pitch, 52.0, 0.13, 0.82);
            let crack = synth_swept_noise(&mut rng, 0.065, 2, 1450.0 * pitch, 480.0, 1.5, 0.002, 2.8);
            let cloth = synth_swept_noise(&mut rng, 0.11, 0, 520.0, 210.0, 0.8, 0.004, 2.2);
            sb.mix_mono_panned(0.0, &m, 0.86, 0.0);
            sb.mix_mono_panned(0.0, &crack, 0.56, 0.08);
            sb.mix_mono_panned(0.008, &cloth, 0.36, -0.08);
            sb.apply_micro_room(0.14, 15.0, 22.0, 0.28, 0.42);
            sb
        }
        "blade_slash" => {
            target_peak = 0.70;
            let mut sb = StereoBuf::new(0.24);
            let whoosh = synth_swept_noise(&mut rng, 0.19, 2, 3100.0 * pitch, 520.0, 1.8, 0.012, 1.7);
            let mut steel = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut steel,
                0.015,
                &[(1980.0 * pitch, 0.25, 22.0), (3420.0 * pitch, 0.14, 28.0)],
                0.16,
                18.0,
                0.35,
            );
            sb.mix_mono_panned(0.0, &whoosh, 0.82, -0.18);
            sb.mix_mono_panned(0.0, &steel, 0.58, 0.20);
            sb.apply_micro_room(0.16, 18.0, 25.0, 0.28, 0.50);
            sb
        }
        "crit" => {
            target_peak = 0.84;
            let mut sb = StereoBuf::new(0.38);
            let mut m = vec![0.0f32; sb.frames()];
            add_sub_boom(&mut m, 0.0, 195.0, 42.0, 0.28, 0.90);
            add_modal_strike(
                &mut m,
                0.0,
                &[(1320.0 * pitch, 0.42, 14.0), (2210.0 * pitch, 0.30, 19.0), (3680.0, 0.16, 28.0)],
                0.14,
                26.0,
                0.55,
            );
            let snap = synth_swept_noise(&mut rng, 0.09, 1, 2200.0, 780.0, 1.0, 0.002, 2.5);
            sb.mix_mono_panned(0.0, &m, 0.88, 0.0);
            sb.mix_mono_panned(0.0, &snap, 0.62, 0.0);
            sb.apply_micro_room(0.24, 26.0, 38.0, 0.38, 0.46);
            sb
        }
        "parry" => {
            target_peak = 0.76;
            let mut sb = StereoBuf::new(0.42);
            let mut ml = vec![0.0f32; sb.frames()];
            let mut mr = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut ml,
                0.0,
                &[
                    (1180.0 * pitch, 0.46, 11.0),
                    (1840.0 * pitch, 0.36, 15.0),
                    (2790.0 * pitch, 0.28, 22.0),
                ],
                0.06,
                25.0,
                0.62,
            );
            add_modal_strike(
                &mut mr,
                0.006,
                &[
                    (1235.0 * pitch, 0.42, 10.5),
                    (1920.0 * pitch, 0.34, 14.0),
                    (3120.0, 0.22, 24.0),
                ],
                0.05,
                25.0,
                0.58,
            );
            let spark = synth_swept_noise(&mut rng, 0.075, 1, 3200.0, 1400.0, 0.9, 0.002, 2.9);
            sb.mix_mono_panned(0.0, &ml, 0.78, -0.25);
            sb.mix_mono_panned(0.0, &mr, 0.78, 0.25);
            sb.mix_mono_panned(0.0, &spark, 0.36, 0.0);
            sb.apply_micro_room(0.24, 22.0, 31.0, 0.38, 0.52);
            sb
        }
        "technique" => {
            target_peak = 0.72;
            let mut sb = StereoBuf::new(0.50);
            let air = synth_swept_noise(&mut rng, 0.26, 2, 1800.0, 460.0, 1.8, 0.015, 1.6);
            let p1 = synth_pluck(&mut rng, 293.66, 0.38, 0.30, 0.9968);
            let p2 = synth_pluck(&mut rng, 440.0, 0.36, 0.28, 0.9970);
            let p3 = synth_pluck(&mut rng, 587.33, 0.38, 0.26, 0.9972);
            sb.mix_mono_panned(0.0, &air, 0.44, -0.15);
            sb.mix_mono_panned(0.0, &p1, 0.48, -0.22);
            sb.mix_mono_panned(0.035, &p2, 0.46, 0.0);
            sb.mix_mono_panned(0.075, &p3, 0.50, 0.24);
            sb.apply_micro_room(0.24, 26.0, 36.0, 0.38, 0.46);
            sb
        }
        "death_gong" => {
            target_peak = 0.80;
            let mut sb = StereoBuf::new(1.85);
            let mut m = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut m,
                0.0,
                &[
                    (88.0, 0.65, 1.8),
                    (131.5, 0.38, 2.2),
                    (242.0, 0.30, 2.8),
                    (374.0, 0.22, 3.6),
                    (592.0, 0.14, 4.9),
                ],
                0.05,
                6.0,
                0.78,
            );
            let wash = synth_swept_noise(&mut rng, 0.85, 0, 950.0, 340.0, 0.8, 0.015, 2.4);
            sb.mix_mono_panned(0.0, &m, 0.85, 0.0);
            sb.mix_mono_panned(0.0, &wash, 0.26, 0.15);
            sb.apply_micro_room(0.38, 42.0, 58.0, 0.52, 0.38);
            sb
        }
        "gong_alarm" => {
            target_peak = 0.80;
            let mut sb = StereoBuf::new(1.20);
            let mut m = vec![0.0f32; sb.frames()];
            for (k, &st) in [0.0f32, 0.34].iter().enumerate() {
                let f = if k == 0 { 196.0 } else { 220.0 };
                add_modal_strike(
                    &mut m,
                    st,
                    &[(f, 0.58, 3.8), (f * 1.48, 0.34, 4.8), (f * 2.41, 0.26, 6.2)],
                    0.06,
                    12.0,
                    0.72,
                );
            }
            sb.mix_mono_panned(0.0, &m, 0.86, 0.0);
            sb.apply_micro_room(0.32, 34.0, 48.0, 0.44, 0.44);
            sb
        }
        "danger" => {
            // Double muted war-drum heartbeat + crisp bamboo clapper warning
            target_peak = 0.72;
            let mut sb = StereoBuf::new(0.46);
            let mut m = vec![0.0f32; sb.frames()];
            add_sub_boom(&mut m, 0.0, 118.0, 52.0, 0.15, 0.78);
            add_sub_boom(&mut m, 0.18, 128.0, 50.0, 0.18, 0.84);
            add_modal_strike(&mut m, 0.0, &[(780.0, 0.30, 55.0), (1560.0, 0.18, 70.0)], 0.12, 40.0, 0.42);
            sb.mix_mono_panned(0.0, &m, 0.85, 0.0);
            sb.apply_micro_room(0.18, 22.0, 30.0, 0.32, 0.38);
            sb
        }

        // ---------------------------------------------------------------------
        // Cultivation & Tribulation
        // ---------------------------------------------------------------------
        "meditate" => {
            target_peak = 0.62;
            let mut sb = StereoBuf::new(1.15);
            let mut bowl = vec![0.0f32; sb.frames()];
            // Singing bowl with delicate beating harmonic pair
            add_modal_strike(
                &mut bowl,
                0.0,
                &[(293.66, 0.45, 2.2), (296.4, 0.25, 2.2), (805.0, 0.20, 3.6), (1480.0, 0.10, 5.4)],
                0.0,
                1.0,
                0.56,
            );
            let q1 = synth_pluck(&mut rng, 440.0, 0.68, 0.14, 0.9978);
            let q2 = synth_pluck(&mut rng, 587.33, 0.72, 0.14, 0.9980);
            sb.mix_mono_panned(0.0, &bowl, 0.72, 0.0);
            sb.mix_mono_panned(0.14, &q1, 0.34, -0.22);
            sb.mix_mono_panned(0.32, &q2, 0.32, 0.22);
            sb.apply_micro_room(0.38, 38.0, 54.0, 0.50, 0.44);
            sb
        }
        "breakthrough" => {
            // Qi gather swell -> breakthrough boom -> golden bianzhong + guzheng ascent
            target_peak = 0.84;
            let mut sb = StereoBuf::new(1.85);
            let gather = synth_swept_noise(&mut rng, 0.28, 2, 260.0, 1450.0, 2.2, 0.18, 0.9);
            let mut m = vec![0.0f32; sb.frames()];
            add_sub_boom(&mut m, 0.22, 130.0, 44.0, 0.45, 0.78);
            let scale = [293.66f32, 392.0, 440.0, 587.33, 783.99, 880.0];
            for (k, &f) in scale.iter().enumerate() {
                let st = 0.22 + k as f32 * 0.085;
                let p = synth_pluck(&mut rng, f, 1.05, 0.24, 0.9982);
                sb.mix_mono_panned(st, &p, 0.44, -0.42 + k as f32 * 0.17);
                add_modal_strike(&mut m, st + 0.02, &[(f * 2.0, 0.18, 3.0), (f * 3.01, 0.09, 4.8)], 0.0, 1.0, 0.26);
            }
            sb.mix_mono_panned(0.0, &gather, 0.36, 0.0);
            sb.mix_mono_panned(0.0, &m, 0.72, 0.0);
            sb.apply_micro_room(0.40, 44.0, 62.0, 0.54, 0.48);
            sb
        }
        "tribulation" => {
            target_peak = 0.86;
            let mut sb = StereoBuf::new(1.25);
            let mut m = vec![0.0f32; sb.frames()];
            let snap = synth_swept_noise(&mut rng, 0.14, 1, 2400.0, 680.0, 0.9, 0.002, 2.4);
            let thunder_l = synth_swept_noise(&mut rng, 1.15, 0, 420.0 * pitch, 95.0, 1.1, 0.02, 1.35);
            let thunder_r = synth_swept_noise(&mut rng, 1.15, 0, 380.0 * pitch, 82.0, 1.0, 0.04, 1.30);
            add_sub_boom(&mut m, 0.0, 112.0, 32.0, 0.78, 0.88);
            sb.mix_mono_panned(0.0, &snap, 0.78, 0.0);
            sb.mix_mono_panned(0.02, &thunder_l, 0.76, -0.42);
            sb.mix_mono_panned(0.04, &thunder_r, 0.76, 0.42);
            sb.mix_mono_panned(0.0, &m, 0.78, 0.0);
            sb.apply_micro_room(0.36, 46.0, 64.0, 0.48, 0.36);
            sb
        }

        // ---------------------------------------------------------------------
        // 9 Custom Dao Forge Motifs + Earth Crack + 4 Knockback Impacts
        // ---------------------------------------------------------------------
        "vfx_sword_crescent" => {
            target_peak = 0.74;
            let mut sb = StereoBuf::new(0.36);
            let arc = synth_swept_noise(&mut rng, 0.24, 2, 3400.0 * pitch, 640.0, 2.1, 0.010, 1.6);
            let mut ring = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut ring,
                0.01,
                &[(1520.0 * pitch, 0.40, 10.5), (2285.0 * pitch, 0.28, 13.5), (3810.0, 0.14, 22.0)],
                -0.08,
                10.0,
                0.50,
            );
            sb.mix_mono_panned(0.0, &arc, 0.78, -0.22);
            sb.mix_mono_panned(0.0, &ring, 0.68, 0.22);
            sb.apply_micro_room(0.22, 22.0, 32.0, 0.36, 0.50);
            sb
        }
        "vfx_jagged_lightning" => {
            target_peak = 0.80;
            let mut sb = StereoBuf::new(0.52);
            let mut m = vec![0.0f32; sb.frames()];
            for k in 0..4 {
                let st = k as f32 * 0.042 + rng.next_unit() * 0.012;
                let crack = synth_swept_noise(&mut rng, 0.065, 1, 2900.0 * pitch, 950.0, 1.3, 0.002, 2.7);
                sb.mix_mono_panned(st, &crack, 0.74 - k as f32 * 0.11, (k as f32 - 1.5) * 0.28);
            }
            add_sub_boom(&mut m, 0.02, 138.0, 42.0, 0.36, 0.62);
            let rumble = synth_swept_noise(&mut rng, 0.42, 0, 520.0, 120.0, 1.1, 0.02, 1.6);
            sb.mix_mono_panned(0.0, &m, 0.76, 0.0);
            sb.mix_mono_panned(0.04, &rumble, 0.46, 0.12);
            sb.apply_micro_room(0.28, 30.0, 42.0, 0.40, 0.42);
            sb
        }
        "vfx_flame_wave" => {
            target_peak = 0.76;
            let mut sb = StereoBuf::new(0.52);
            let roar_l = synth_swept_noise(&mut rng, 0.46, 2, 340.0 * pitch, 980.0, 0.9, 0.045, 1.45);
            let roar_r = synth_swept_noise(&mut rng, 0.46, 0, 820.0 * pitch, 260.0, 0.8, 0.035, 1.55);
            sb.mix_mono_panned(0.0, &roar_l, 0.72, -0.32);
            sb.mix_mono_panned(0.015, &roar_r, 0.68, 0.32);
            for k in 0..5 {
                let st = 0.04 + k as f32 * 0.065 + rng.next_unit() * 0.02;
                let pop = synth_swept_noise(&mut rng, 0.028, 1, 2400.0, 1200.0, 1.5, 0.002, 3.0);
                sb.mix_mono_panned(st, &pop, 0.36, (rng.next_unit() - 0.5) * 0.65);
            }
            sb.apply_micro_room(0.20, 22.0, 32.0, 0.30, 0.40);
            sb
        }
        "vfx_frost_lance" => {
            target_peak = 0.70;
            let mut sb = StereoBuf::new(0.48);
            let whistle = synth_swept_noise(&mut rng, 0.24, 2, 3800.0 * pitch, 1450.0, 3.8, 0.01, 1.8);
            let mut shards = vec![0.0f32; sb.frames()];
            for k in 0..5 {
                let f = (1680.0 + k as f32 * 390.0) * pitch;
                add_modal_strike(
                    &mut shards,
                    0.02 + k as f32 * 0.038,
                    &[(f, 0.32, 16.0), (f * 1.62, 0.18, 24.0)],
                    0.0,
                    1.0,
                    0.42,
                );
            }
            sb.mix_mono_panned(0.0, &whistle, 0.58, -0.18);
            sb.mix_mono_panned(0.0, &shards, 0.72, 0.20);
            sb.apply_micro_room(0.28, 26.0, 38.0, 0.44, 0.58);
            sb
        }
        "vfx_lotus_bloom" => {
            target_peak = 0.68;
            let mut sb = StereoBuf::new(0.76);
            let breath = synth_swept_noise(&mut rng, 0.38, 2, 620.0, 1480.0, 2.0, 0.08, 1.5);
            sb.mix_mono_panned(0.0, &breath, 0.28, 0.0);
            let notes = [587.33f32, 659.25, 880.0, 1174.66];
            for (k, &f) in notes.iter().enumerate() {
                let p = synth_pluck(&mut rng, f, 0.60, 0.18, 0.9976);
                sb.mix_mono_panned(k as f32 * 0.055, &p, 0.44, -0.35 + k as f32 * 0.23);
            }
            sb.apply_micro_room(0.34, 34.0, 48.0, 0.48, 0.50);
            sb
        }
        "vfx_blood_slash" => {
            target_peak = 0.78;
            let mut sb = StereoBuf::new(0.36);
            let mut m = vec![0.0f32; sb.frames()];
            add_sub_boom(&mut m, 0.0, 148.0, 44.0, 0.24, 0.85);
            let rip = synth_swept_noise(&mut rng, 0.22, 2, 1950.0 * pitch, 340.0, 1.5, 0.008, 1.7);
            let wet = synth_swept_noise(&mut rng, 0.16, 0, 740.0, 220.0, 2.4, 0.015, 2.1);
            sb.mix_mono_panned(0.0, &m, 0.82, 0.0);
            sb.mix_mono_panned(0.0, &rip, 0.68, -0.2);
            sb.mix_mono_panned(0.03, &wet, 0.48, 0.2);
            sb.apply_micro_room(0.20, 20.0, 29.0, 0.32, 0.36);
            sb
        }
        "vfx_ink_seal" => {
            target_peak = 0.72;
            let mut sb = StereoBuf::new(0.56);
            let brush = synth_swept_noise(&mut rng, 0.16, 2, 1550.0 * pitch, 720.0, 1.6, 0.014, 1.7);
            let mut stamp = vec![0.0f32; sb.frames()];
            add_modal_strike(&mut stamp, 0.10, &[(185.0, 0.58, 28.0), (420.0, 0.34, 38.0)], 0.18, 35.0, 0.68);
            add_modal_strike(&mut stamp, 0.11, &[(587.33, 0.36, 4.8), (1174.66, 0.16, 7.2)], 0.0, 1.0, 0.44);
            sb.mix_mono_panned(0.0, &brush, 0.52, -0.25);
            sb.mix_mono_panned(0.0, &stamp, 0.80, 0.08);
            sb.apply_micro_room(0.28, 30.0, 42.0, 0.42, 0.46);
            sb
        }
        "stance_shift" => {
            target_peak = 0.48;
            let mut sb = StereoBuf::new(0.20);
            let silk = synth_swept_noise(&mut rng, 0.14, 2, 900.0 * pitch, 2100.0, 1.4, 0.012, 2.2);
            let mut bell = vec![0.0f32; sb.frames()];
            add_modal_strike(&mut bell, 0.02, &[(659.25 * pitch, 0.35, 16.0), (1318.5 * pitch, 0.18, 24.0)], 0.0, 1.0, 0.55);
            sb.mix_mono_panned(0.0, &silk, 0.62, -0.20);
            sb.mix_mono_panned(0.0, &bell, 0.58, 0.20);
            sb.apply_micro_room(0.14, 16.0, 22.0, 0.24, 0.36);
            sb
        }
        "parry_ring" => {
            target_peak = 0.72;
            let mut sb = StereoBuf::new(0.42);
            let mut steel = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut steel,
                0.0,
                &[(1180.0 * pitch, 0.52, 8.5), (2420.0 * pitch, 0.34, 14.0), (3680.0 * pitch, 0.18, 22.0)],
                0.28,
                55.0,
                0.85,
            );
            sb.mix_mono_panned(0.0, &steel, 0.90, 0.0);
            sb.apply_micro_room(0.22, 22.0, 32.0, 0.38, 0.48);
            sb
        }
        "ink_finisher" => {
            target_peak = 0.80;
            let mut sb = StereoBuf::new(0.68);
            let slash = synth_swept_noise(&mut rng, 0.18, 2, 2800.0 * pitch, 460.0, 1.5, 0.01, 1.9);
            let mut gong = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut gong,
                0.06,
                &[(110.0 * pitch, 0.72, 3.6), (220.5 * pitch, 0.46, 5.2), (331.0 * pitch, 0.24, 7.5), (880.0 * pitch, 0.14, 12.0)],
                0.22,
                38.0,
                0.85,
            );
            sb.mix_mono_panned(0.0, &slash, 0.75, -0.35);
            sb.mix_mono_panned(0.0, &gong, 0.92, 0.05);
            sb.apply_micro_room(0.32, 34.0, 46.0, 0.48, 0.52);
            sb
        }
        "vfx_phantom_dash" => {
            target_peak = 0.66;
            let mut sb = StereoBuf::new(0.30);
            let sw1 = synth_swept_noise(&mut rng, 0.22, 2, 520.0, 2400.0 * pitch, 1.5, 0.02, 1.9);
            let sw2 = synth_swept_noise(&mut rng, 0.18, 2, 2100.0 * pitch, 480.0, 1.6, 0.01, 2.0);
            sb.mix_mono_panned(0.0, &sw1, 0.72, -0.45);
            sb.mix_mono_panned(0.06, &sw2, 0.68, 0.45);
            sb.apply_micro_room(0.18, 20.0, 28.0, 0.28, 0.50);
            sb
        }
        "vfx_void_shockwave" => {
            target_peak = 0.82;
            let mut sb = StereoBuf::new(0.66);
            let mut m = vec![0.0f32; sb.frames()];
            add_sub_boom(&mut m, 0.0, 145.0, 36.0, 0.52, 0.90);
            add_modal_strike(
                &mut m,
                0.02,
                &[(330.0 * pitch, 0.24, 5.2), (692.0 * pitch, 0.20, 6.8), (1188.0, 0.12, 9.5)],
                -0.24,
                5.0,
                0.42,
            );
            let halo = synth_swept_noise(&mut rng, 0.48, 2, 1800.0, 340.0, 2.2, 0.02, 1.6);
            sb.mix_mono_panned(0.0, &m, 0.82, 0.0);
            sb.mix_mono_panned(0.02, &halo, 0.44, 0.0);
            sb.apply_micro_room(0.36, 40.0, 56.0, 0.50, 0.42);
            sb
        }
        "vfx_earth_crack" => {
            target_peak = 0.80;
            let mut sb = StereoBuf::new(0.56);
            let mut m = vec![0.0f32; sb.frames()];
            add_sub_boom(&mut m, 0.0, 125.0, 38.0, 0.42, 0.88);
            let crunch = synth_swept_noise(&mut rng, 0.36, 0, 780.0 * pitch, 140.0, 1.2, 0.004, 1.8);
            sb.mix_mono_panned(0.0, &m, 0.80, 0.0);
            sb.mix_mono_panned(0.0, &crunch, 0.72, 0.0);
            for k in 0..4 {
                let st = 0.04 + k as f32 * 0.055;
                let pebble = synth_swept_noise(&mut rng, 0.045, 2, 1200.0 + k as f32 * 220.0, 520.0, 2.0, 0.002, 2.8);
                sb.mix_mono_panned(st, &pebble, 0.42, (k as f32 - 1.5) * 0.32);
            }
            sb.apply_micro_room(0.24, 24.0, 34.0, 0.36, 0.34);
            sb
        }
        "impact_door" => {
            target_peak = 0.78;
            let mut sb = StereoBuf::new(0.42);
            let mut m = vec![0.0f32; sb.frames()];
            add_sub_boom(&mut m, 0.0, 160.0, 55.0, 0.16, 0.78);
            add_modal_strike(&mut m, 0.0, &[(210.0 * pitch, 0.55, 26.0), (490.0 * pitch, 0.42, 34.0)], 0.25, 32.0, 0.65);
            let snap = synth_swept_noise(&mut rng, 0.18, 2, 1850.0, 480.0, 1.4, 0.003, 2.1);
            sb.mix_mono_panned(0.0, &m, 0.80, 0.0);
            sb.mix_mono_panned(0.0, &snap, 0.72, -0.18);
            for k in 0..3 {
                let st = 0.06 + k as f32 * 0.05;
                let spl = synth_swept_noise(&mut rng, 0.055, 2, 1320.0 + k as f32 * 260.0, 620.0, 2.2, 0.002, 2.6);
                sb.mix_mono_panned(st, &spl, 0.38, (k as f32 - 1.0) * 0.35);
            }
            sb.apply_micro_room(0.20, 20.0, 30.0, 0.32, 0.40);
            sb
        }
        "impact_wall" => {
            target_peak = 0.82;
            let mut sb = StereoBuf::new(0.50);
            let mut m = vec![0.0f32; sb.frames()];
            add_sub_boom(&mut m, 0.0, 135.0, 38.0, 0.32, 0.88);
            let slam = synth_swept_noise(&mut rng, 0.28, 0, 880.0, 160.0, 1.0, 0.003, 1.9);
            sb.mix_mono_panned(0.0, &m, 0.82, 0.0);
            sb.mix_mono_panned(0.0, &slam, 0.68, 0.0);
            for k in 0..4 {
                let st = 0.07 + k as f32 * 0.062;
                let rb = synth_swept_noise(&mut rng, 0.05, 2, 1100.0 + k as f32 * 180.0, 480.0, 1.9, 0.002, 2.8);
                sb.mix_mono_panned(st, &rb, 0.42, (k as f32 - 1.5) * 0.30);
            }
            sb.apply_micro_room(0.26, 26.0, 36.0, 0.38, 0.36);
            sb
        }
        "impact_water" => {
            target_peak = 0.74;
            let mut sb = StereoBuf::new(0.46);
            let mut m = vec![0.0f32; sb.frames()];
            add_sub_boom(&mut m, 0.0, 155.0, 62.0, 0.14, 0.55);
            let pl = synth_swept_noise(&mut rng, 0.32, 2, 1850.0 * pitch, 380.0, 0.9, 0.008, 1.6);
            let foam = synth_swept_noise(&mut rng, 0.36, 1, 2100.0, 950.0, 0.8, 0.025, 1.8);
            sb.mix_mono_panned(0.0, &m, 0.58, 0.0);
            sb.mix_mono_panned(0.0, &pl, 0.78, -0.15);
            sb.mix_mono_panned(0.04, &foam, 0.46, 0.22);
            sb.apply_micro_room(0.24, 24.0, 34.0, 0.34, 0.48);
            sb
        }
        "impact_fire" => {
            target_peak = 0.76;
            let mut sb = StereoBuf::new(0.46);
            let flare = synth_swept_noise(&mut rng, 0.38, 2, 420.0 * pitch, 1450.0, 1.0, 0.022, 1.55);
            let sub = synth_swept_noise(&mut rng, 0.34, 0, 520.0, 150.0, 0.9, 0.015, 1.7);
            sb.mix_mono_panned(0.0, &flare, 0.78, -0.18);
            sb.mix_mono_panned(0.01, &sub, 0.62, 0.18);
            sb.apply_micro_room(0.22, 22.0, 32.0, 0.32, 0.42);
            sb
        }

        // ---------------------------------------------------------------------
        // 8 Living-World Stereo Ambient Accents
        // ---------------------------------------------------------------------
        "acc_temple_bell" => {
            target_peak = 0.62;
            let mut sb = StereoBuf::new(2.20);
            let mut m = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut m,
                0.0,
                &[(146.83, 0.55, 1.5), (293.66, 0.32, 1.9), (441.5, 0.22, 2.4), (712.0, 0.12, 3.4)],
                0.0,
                1.0,
                0.68,
            );
            sb.mix_mono_panned(0.0, &m, 0.80, -0.15);
            sb.apply_micro_room(0.42, 48.0, 68.0, 0.56, 0.36);
            sb
        }
        "acc_bamboo_chime" => {
            target_peak = 0.56;
            let mut sb = StereoBuf::new(1.25);
            let knocks = [(0.0f32, 460.0f32, -0.32f32), (0.28, 587.33, 0.28), (0.62, 523.25, -0.12)];
            for &(st, f, pan) in &knocks {
                let mut m = vec![0.0f32; sb.frames()];
                add_modal_strike(&mut m, st, &[(f, 0.48, 12.0), (f * 2.04, 0.20, 18.0)], 0.03, 18.0, 0.55);
                sb.mix_mono_panned(0.0, &m, 0.72, pan);
            }
            sb.apply_micro_room(0.30, 32.0, 44.0, 0.42, 0.44);
            sb
        }
        "acc_crane_call" => {
            target_peak = 0.52;
            let mut sb = StereoBuf::new(1.05);
            let mut m = vec![0.0f32; sb.frames()];
            add_modal_strike(&mut m, 0.0, &[(1180.0, 0.44, 3.4), (2340.0, 0.16, 4.6)], -0.14, 4.2, 0.50);
            add_modal_strike(&mut m, 0.34, &[(1090.0, 0.36, 4.0), (2180.0, 0.12, 5.2)], 0.10, 5.0, 0.44);
            let breath = synth_swept_noise(&mut rng, 0.72, 2, 1320.0, 960.0, 4.5, 0.08, 1.5);
            sb.mix_mono_panned(0.0, &m, 0.65, 0.18);
            sb.mix_mono_panned(0.0, &breath, 0.24, 0.18);
            sb.apply_micro_room(0.38, 44.0, 62.0, 0.52, 0.44);
            sb
        }
        "acc_night_owl" => {
            target_peak = 0.52;
            let mut sb = StereoBuf::new(1.15);
            let mut m = vec![0.0f32; sb.frames()];
            let sr = SFX_SAMPLE_RATE as f32;
            for &(st, dur, f0, f1) in &[(0.04f32, 0.26f32, 415.0f32, 365.0f32), (0.46, 0.34, 392.0, 330.0)] {
                let s0 = (st * sr) as usize;
                let len = (dur * sr) as usize;
                let mut ph = 0.0f32;
                for i in 0..len.min(m.len().saturating_sub(s0)) {
                    let u = i as f32 / len.max(1) as f32;
                    let f = f0 + (f1 - f0) * u;
                    ph += TAU * f / sr;
                    let env = (u * PI).sin().powf(1.3);
                    m[s0 + i] += ph.sin() * env * 0.58;
                }
            }
            sb.mix_mono_panned(0.0, &m, 0.76, -0.24);
            sb.apply_micro_room(0.36, 40.0, 56.0, 0.48, 0.36);
            sb
        }
        "acc_cavern_drip" => {
            target_peak = 0.56;
            let mut sb = StereoBuf::new(1.05);
            let mut m = vec![0.0f32; sb.frames()];
            add_modal_strike(&mut m, 0.0, &[(860.0, 0.55, 22.0), (1540.0, 0.22, 30.0)], -0.46, 20.0, 0.62);
            sb.mix_mono_panned(0.0, &m, 0.78, 0.14);
            sb.apply_micro_room(0.46, 52.0, 74.0, 0.58, 0.50);
            sb
        }
        "acc_celestial_chime" => {
            target_peak = 0.56;
            let mut sb = StereoBuf::new(1.70);
            let notes = [(0.0f32, 880.0f32, -0.35f32), (0.28, 1318.51, 0.35), (0.58, 1760.0, 0.0)];
            for &(st, f, pan) in &notes {
                let mut m = vec![0.0f32; sb.frames()];
                add_modal_strike(&mut m, st, &[(f, 0.40, 2.2), (f * 2.0, 0.14, 3.4)], 0.0, 1.0, 0.48);
                sb.mix_mono_panned(0.0, &m, 0.72, pan);
            }
            sb.apply_micro_room(0.44, 48.0, 66.0, 0.56, 0.52);
            sb
        }
        "acc_distant_thunder" => {
            target_peak = 0.64;
            let mut sb = StereoBuf::new(2.0);
            let rl = synth_swept_noise(&mut rng, 1.85, 0, 260.0, 68.0, 1.0, 0.24, 1.35);
            let rr = synth_swept_noise(&mut rng, 1.85, 0, 235.0, 62.0, 0.9, 0.32, 1.30);
            sb.mix_mono_panned(0.0, &rl, 0.78, -0.48);
            sb.mix_mono_panned(0.10, &rr, 0.78, 0.48);
            sb.apply_micro_room(0.38, 52.0, 74.0, 0.50, 0.30);
            sb
        }
        "acc_hearth_crackle" => {
            target_peak = 0.52;
            let mut sb = StereoBuf::new(0.85);
            for (k, &st) in [0.02f32, 0.19, 0.41, 0.63].iter().enumerate() {
                let pop = synth_swept_noise(
                    &mut rng,
                    0.032 + (k as f32) * 0.008,
                    1,
                    2100.0 + k as f32 * 260.0,
                    920.0,
                    1.6,
                    0.002,
                    3.0,
                );
                sb.mix_mono_panned(st, &pop, 0.55 - (k % 2) as f32 * 0.14, (k as f32 - 1.5) * 0.26);
            }
            let warm = synth_swept_noise(&mut rng, 0.75, 0, 340.0, 180.0, 0.8, 0.06, 1.4);
            sb.mix_mono_panned(0.0, &warm, 0.28, 0.0);
            sb.apply_micro_room(0.14, 16.0, 22.0, 0.24, 0.40);
            sb
        }

        // ---------------------------------------------------------------------
        // Phase 2 Rainy Inn, Tavern Brawl & Storyteller (3)
        // ---------------------------------------------------------------------
        "jar_shatter" => {
            target_peak = 0.78;
            let mut sb = StereoBuf::new(0.62);
            let mut body = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut body,
                0.0,
                &[(520.0 * pitch, 0.62, 26.0), (1180.0 * pitch, 0.44, 34.0)],
                0.15,
                22.0,
                0.85,
            );
            let shards = [
                (0.03f32, 1980.0f32, -0.42f32),
                (0.075, 2740.0, 0.36),
                (0.125, 2320.0, -0.22),
                (0.19, 3420.0, 0.48),
                (0.27, 4050.0, -0.18),
            ];
            for &(st, f, pan) in &shards {
                let mut m = vec![0.0f32; sb.frames()];
                add_modal_strike(
                    &mut m,
                    st,
                    &[(f * pitch, 0.42, 48.0), (f * 1.41 * pitch, 0.24, 62.0)],
                    0.04,
                    44.0,
                    0.65,
                );
                sb.mix_mono_panned(0.0, &m, 0.62, pan);
            }
            let splash = synth_swept_noise(&mut rng, 0.42, 2, 1650.0 * pitch, 640.0, 1.1, 0.015, 1.8);
            sb.mix_mono_panned(0.0, &body, 0.78, 0.0);
            sb.mix_mono_panned(0.02, &splash, 0.60, 0.10);
            sb.apply_micro_room(0.26, 20.0, 30.0, 0.32, 0.44);
            sb
        }
        "storyteller_clapper" => {
            target_peak = 0.74;
            let mut sb = StereoBuf::new(0.42);
            let mut strike1 = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut strike1,
                0.0,
                &[(780.0 * pitch, 0.68, 36.0), (1560.0 * pitch, 0.46, 48.0), (2680.0 * pitch, 0.30, 66.0)],
                0.18,
                54.0,
                0.88,
            );
            let mut strike2 = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut strike2,
                0.145,
                &[(835.0 * pitch, 0.72, 34.0), (1670.0 * pitch, 0.50, 44.0), (2840.0 * pitch, 0.34, 62.0)],
                0.20,
                58.0,
                0.92,
            );
            sb.mix_mono_panned(0.0, &strike1, 0.85, -0.18);
            sb.mix_mono_panned(0.0, &strike2, 0.90, 0.18);
            sb.apply_micro_room(0.22, 18.0, 26.0, 0.28, 0.46);
            sb
        }
        "stool_crash" => {
            target_peak = 0.80;
            let mut sb = StereoBuf::new(0.48);
            let mut thud = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut thud,
                0.0,
                &[(145.0 * pitch, 0.76, 18.0), (290.0 * pitch, 0.48, 28.0)],
                0.22,
                32.0,
                0.90,
            );
            let splinter = synth_swept_noise(&mut rng, 0.16, 2, 1480.0 * pitch, 420.0, 1.4, 0.004, 2.2);
            let scrape = synth_swept_noise(&mut rng, 0.28, 2, 680.0 * pitch, 240.0, 1.8, 0.03, 1.6);
            sb.mix_mono_panned(0.0, &thud, 0.88, -0.08);
            sb.mix_mono_panned(0.01, &splinter, 0.72, 0.24);
            sb.mix_mono_panned(0.06, &scrape, 0.48, -0.22);
            sb.apply_micro_room(0.20, 18.0, 26.0, 0.28, 0.42);
            sb
        }

        // ---------------------------------------------------------------------
        // Phase 3 Authentic Cultivation Rituals (3)
        // ---------------------------------------------------------------------
        "core_condense" => {
            target_peak = 0.80;
            let mut sb = StereoBuf::new(1.25);
            let mut cauldron = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut cauldron,
                0.0,
                &[(110.0 * pitch, 0.72, 2.2), (220.0 * pitch, 0.45, 3.0), (330.5 * pitch, 0.28, 4.4)],
                0.0,
                1.0,
                0.85,
            );
            let mut shimmer = vec![0.0f32; sb.frames()];
            add_modal_strike(&mut shimmer, 0.14, &[(587.33 * pitch, 0.42, 3.4), (880.0 * pitch, 0.34, 4.2)], 0.0, 1.0, 0.65);
            add_modal_strike(&mut shimmer, 0.30, &[(1174.66 * pitch, 0.32, 4.8), (1760.0 * pitch, 0.18, 6.2)], 0.0, 1.0, 0.58);
            sb.mix_mono_panned(0.0, &cauldron, 0.82, -0.10);
            sb.mix_mono_panned(0.0, &shimmer, 0.78, 0.18);
            sb.apply_micro_room(0.42, 36.0, 52.0, 0.48, 0.48);
            sb
        }
        "biguan_chime" => {
            target_peak = 0.68;
            let mut sb = StereoBuf::new(1.40);
            let mut bowl = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut bowl,
                0.0,
                &[(293.66 * pitch, 0.64, 1.8), (587.33 * pitch, 0.36, 2.6), (882.0 * pitch, 0.20, 3.5)],
                0.0,
                1.0,
                0.76,
            );
            let breath = synth_swept_noise(&mut rng, 1.15, 2, 520.0 * pitch, 880.0, 1.2, 0.26, 1.4);
            sb.mix_mono_panned(0.0, &bowl, 0.86, 0.06);
            sb.mix_mono_panned(0.04, &breath, 0.28, -0.22);
            sb.apply_micro_room(0.46, 44.0, 62.0, 0.54, 0.42);
            sb
        }
        "reverse_qi_surge" => {
            target_peak = 0.76;
            let mut sb = StereoBuf::new(0.88);
            let mut frost_bell = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut frost_bell,
                0.0,
                &[(415.3 * pitch, 0.54, 4.2), (622.25 * pitch, 0.38, 5.4), (932.3 * pitch, 0.26, 6.8)],
                -0.14,
                3.6,
                0.76,
            );
            let mut yin = vec![0.0f32; sb.frames()];
            add_sub_boom(&mut yin, 0.04, 155.0 * pitch, 52.0, 0.52, 0.74);
            let hiss = synth_swept_noise(&mut rng, 0.48, 2, 2400.0 * pitch, 620.0, 1.6, 0.03, 1.7);
            sb.mix_mono_panned(0.0, &frost_bell, 0.74, -0.20);
            sb.mix_mono_panned(0.0, &yin, 0.80, 0.0);
            sb.mix_mono_panned(0.02, &hiss, 0.48, 0.24);
            sb.apply_micro_room(0.36, 30.0, 44.0, 0.44, 0.44);
            sb
        }
        "face_glance" => {
            // Sharp bamboo fan snap + high guzheng harmonic sweep + low presence pulse
            target_peak = 0.70;
            let mut sb = StereoBuf::new(0.56);
            let fan_snap = synth_swept_noise(&mut rng, 0.09, 2, 3100.0 * pitch, 1450.0, 2.2, 0.004, 2.4);
            let mut pulse = vec![0.0f32; sb.frames()];
            add_sub_boom(&mut pulse, 0.0, 160.0 * pitch, 68.0, 0.28, 0.62);
            let q1 = synth_pluck(&mut rng, 587.33 * pitch, 0.42, 0.30, 0.9965);
            let q2 = synth_pluck(&mut rng, 880.0 * pitch, 0.40, 0.26, 0.9968);
            let mut ring = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut ring,
                0.04,
                &[(1174.66 * pitch, 0.36, 6.2), (1760.0 * pitch, 0.22, 8.8)],
                0.0,
                1.0,
                0.56,
            );
            sb.mix_mono_panned(0.0, &fan_snap, 0.72, 0.14);
            sb.mix_mono_panned(0.0, &pulse, 0.72, 0.0);
            sb.mix_mono_panned(0.03, &q1, 0.56, -0.22);
            sb.mix_mono_panned(0.09, &q2, 0.52, 0.24);
            sb.mix_mono_panned(0.0, &ring, 0.58, 0.08);
            sb.apply_micro_room(0.28, 22.0, 34.0, 0.38, 0.46);
            sb
        }
        "mask_shatter" => {
            // Porcelain/jade crackle + cascading shard chimes + dark opera gong sting
            target_peak = 0.78;
            let mut sb = StereoBuf::new(0.95);
            let crack = synth_swept_noise(&mut rng, 0.16, 1, 3800.0 * pitch, 1100.0, 1.4, 0.004, 2.0);
            let mut shards_l = vec![0.0f32; sb.frames()];
            let mut shards_r = vec![0.0f32; sb.frames()];
            for k in 0..5 {
                let off = 0.02 + k as f32 * 0.045 + rng.next_unit() * 0.015;
                let base = (1620.0 + k as f32 * 310.0) * pitch;
                let dst = if k % 2 == 0 { &mut shards_l } else { &mut shards_r };
                add_modal_strike(
                    dst,
                    off,
                    &[(base, 0.44, 18.0), (base * 1.41, 0.26, 26.0)],
                    0.0,
                    1.0,
                    0.50 - k as f32 * 0.05,
                );
            }
            let mut gong = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut gong,
                0.08,
                &[(138.59 * pitch, 0.66, 2.8), (207.65 * pitch, 0.42, 3.6), (311.13 * pitch, 0.28, 4.9)],
                -0.12,
                2.5,
                0.78,
            );
            sb.mix_mono_panned(0.0, &crack, 0.70, 0.0);
            sb.mix_mono_panned(0.0, &shards_l, 0.76, -0.34);
            sb.mix_mono_panned(0.0, &shards_r, 0.76, 0.34);
            sb.mix_mono_panned(0.0, &gong, 0.84, 0.0);
            sb.apply_micro_room(0.42, 34.0, 48.0, 0.46, 0.42);
            sb
        }
        "blood_oath_bell" => {
            // Solemn bronze temple bell toll + taut bowstring harmonic shimmer
            target_peak = 0.76;
            let mut sb = StereoBuf::new(1.15);
            let mut bell = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut bell,
                0.0,
                &[
                    (196.0 * pitch, 0.70, 1.9),
                    (392.0 * pitch, 0.42, 2.8),
                    (587.33 * pitch, 0.28, 3.9),
                    (824.0 * pitch, 0.16, 5.2),
                ],
                0.0,
                1.0,
                0.86,
            );
            let string_twang = synth_pluck(&mut rng, 293.66 * pitch, 0.65, 0.28, 0.9972);
            let mut thump = vec![0.0f32; sb.frames()];
            add_sub_boom(&mut thump, 0.0, 110.0 * pitch, 54.0, 0.42, 0.56);
            sb.mix_mono_panned(0.0, &bell, 0.86, -0.06);
            sb.mix_mono_panned(0.08, &string_twang, 0.46, 0.22);
            sb.mix_mono_panned(0.0, &thump, 0.66, 0.0);
            sb.apply_micro_room(0.48, 42.0, 58.0, 0.50, 0.44);
            sb
        }
        "weiqi_stone_clack" => {
            // Crisp clam/slate stone click + hollow kaya-wood board resonance
            target_peak = 0.70;
            let mut sb = StereoBuf::new(0.24);
            let mut snap = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut snap,
                0.0,
                &[(1950.0 * pitch, 0.58, 72.0), (3420.0 * pitch, 0.40, 95.0), (4980.0, 0.22, 120.0)],
                0.0,
                1.0,
                0.78,
            );
            let mut wood = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut wood,
                0.004,
                &[(265.0 * pitch, 0.60, 26.0), (540.0 * pitch, 0.34, 34.0)],
                0.08,
                32.0,
                0.68,
            );
            sb.mix_mono_panned(0.0, &snap, 0.82, 0.08);
            sb.mix_mono_panned(0.0, &wood, 0.80, -0.06);
            sb.apply_micro_room(0.18, 16.0, 24.0, 0.28, 0.48);
            sb
        }
        "guqin_moonlight_chord" => {
            // Warm arpeggiated pentatonic Karplus-Strong chord (D4-A4-E5-F#5)
            target_peak = 0.68;
            let mut sb = StereoBuf::new(1.35);
            let n1 = synth_pluck(&mut rng, 293.66 * pitch, 1.15, 0.34, 0.9974);
            let n2 = synth_pluck(&mut rng, 440.0 * pitch, 1.05, 0.30, 0.9972);
            let n3 = synth_pluck(&mut rng, 659.25 * pitch, 0.95, 0.26, 0.9970);
            let n4 = synth_pluck(&mut rng, 739.99 * pitch, 0.85, 0.22, 0.9968);
            sb.mix_mono_panned(0.0, &n1, 0.72, -0.28);
            sb.mix_mono_panned(0.10, &n2, 0.66, -0.08);
            sb.mix_mono_panned(0.20, &n3, 0.62, 0.14);
            sb.mix_mono_panned(0.32, &n4, 0.56, 0.30);
            sb.apply_micro_room(0.46, 40.0, 58.0, 0.52, 0.46);
            sb
        }
        "festival_lantern_chime" => {
            // Shimmering bronze temple chime + pentatonic wind-chime cascade
            target_peak = 0.68;
            let mut sb = StereoBuf::new(0.95);
            let mut chime_l = vec![0.0f32; sb.frames()];
            let mut chime_r = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut chime_l,
                0.0,
                &[(523.25 * pitch, 0.54, 3.2), (1046.5 * pitch, 0.30, 4.4)],
                0.0,
                1.0,
                0.70,
            );
            add_modal_strike(
                &mut chime_r,
                0.09,
                &[(659.25 * pitch, 0.48, 3.8), (1318.5 * pitch, 0.26, 5.2)],
                0.0,
                1.0,
                0.66,
            );
            add_modal_strike(
                &mut chime_l,
                0.20,
                &[(783.99 * pitch, 0.44, 4.1), (1567.98 * pitch, 0.22, 5.6)],
                0.0,
                1.0,
                0.62,
            );
            add_modal_strike(
                &mut chime_r,
                0.31,
                &[(1046.5 * pitch, 0.36, 4.8), (1760.0 * pitch, 0.18, 6.4)],
                0.0,
                1.0,
                0.56,
            );
            sb.mix_mono_panned(0.0, &chime_l, 0.80, -0.26);
            sb.mix_mono_panned(0.0, &chime_r, 0.80, 0.26);
            sb.apply_micro_room(0.42, 34.0, 50.0, 0.48, 0.48);
            sb
        }

        // Unknown cue fallback: crisp soft rosewood tap
        _ => {
            target_peak = 0.48;
            let mut sb = StereoBuf::new(0.075);
            let mut m = vec![0.0f32; sb.frames()];
            add_modal_strike(
                &mut m,
                0.0,
                &[(640.0, 0.52, 78.0), (1420.0, 0.38, 95.0)],
                0.18,
                60.0,
                0.62,
            );
            sb.mix_mono_panned(0.0, &m, 0.80, 0.0);
            sb
        }
    };

    stereo.apply_spatial_pan(pan_pct);
    stereo.finalize_pcm(target_peak)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode_stereo(pcm: &[u8]) -> (Vec<f32>, Vec<f32>) {
        let frames = pcm.len() / 4;
        let mut l = Vec::with_capacity(frames);
        let mut r = Vec::with_capacity(frames);
        for chunk in pcm.as_chunks::<4>().0 {
            let il = i16::from_le_bytes([chunk[0], chunk[1]]);
            let ir = i16::from_le_bytes([chunk[2], chunk[3]]);
            l.push(il as f32 / 32768.0);
            r.push(ir as f32 / 32768.0);
        }
        (l, r)
    }

    fn rms(xs: &[f32]) -> f32 {
        if xs.is_empty() {
            return 0.0;
        }
        let sum: f32 = xs.iter().map(|x| x * x).sum();
        (sum / xs.len() as f32).sqrt()
    }

    #[test]
    fn all_sfx_cues_pass_dsp_quality_gates() {
        for &cue in all_sfx_cues() {
            let vc = sfx_variant_count(cue);
            assert!(vc >= 1, "cue {cue} must have at least 1 variant");
            let mut var0: Option<(Vec<f32>, Vec<f32>)> = None;
            for v in 0..vc {
                let pcm = render_sfx_pcm(cue, v, 0);
                assert!(!pcm.is_empty(), "cue {cue} v{v} produced empty PCM");
                assert_eq!(pcm.len() % 4, 0, "cue {cue} v{v} not stereo frame-aligned");
                let (l, r) = decode_stereo(&pcm);
                let peak = l
                    .iter()
                    .chain(r.iter())
                    .fold(0.0f32, |acc, s| acc.max(s.abs()));
                let r_all = 0.5 * (rms(&l) + rms(&r));
                let dc_l = l.iter().sum::<f32>() / l.len() as f32;
                let dc_r = r.iter().sum::<f32>() / r.len() as f32;
                let tail_max = l[l.len().saturating_sub(16)..]
                    .iter()
                    .chain(r[r.len().saturating_sub(16)..].iter())
                    .fold(0.0f32, |acc, s| acc.max(s.abs()));

                assert!(peak <= 0.96, "cue {cue} v{v} clipped: peak={peak:.4}");
                assert!(r_all >= 0.008, "cue {cue} v{v} too quiet: rms={r_all:.4}");
                assert!(dc_l.abs() < 0.02 && dc_r.abs() < 0.02, "cue {cue} v{v} DC offset: {dc_l:.4}, {dc_r:.4}");
                assert!(tail_max < 0.05, "cue {cue} v{v} tail click: {tail_max:.4}");

                if v == 0 {
                    var0 = Some((l, r));
                } else if v == 1
                    && let Some((ref l0, _)) = var0
                {
                    let n = l.len().min(l0.len());
                    let diff_rms = (l[..n]
                        .iter()
                        .zip(l0[..n].iter())
                        .map(|(a, b)| (a - b) * (a - b))
                        .sum::<f32>()
                        / n as f32)
                        .sqrt();
                    assert!(diff_rms > 0.003, "cue {cue} v0 and v1 too similar: diff_rms={diff_rms:.5}");
                }
            }
        }

        for cue in ["blade_slash", "vfx_flame_wave"] {
            let (ll, lr) = decode_stereo(&render_sfx_pcm(cue, 0, -45));
            assert!(
                rms(&ll) > rms(&lr) * 1.15,
                "left pan failed for {cue}: L={:.4} R={:.4}",
                rms(&ll),
                rms(&lr)
            );
            let (rl, rr) = decode_stereo(&render_sfx_pcm(cue, 0, 45));
            assert!(
                rms(&rr) > rms(&rl) * 1.15,
                "right pan failed for {cue}: L={:.4} R={:.4}",
                rms(&rl),
                rms(&rr)
            );
        }
    }
}
