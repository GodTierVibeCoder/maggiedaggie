//! Zero-asset 32 kHz Stereo Traditional Chinese Xianxia/Wuxia Music Synthesizer.
//!
//! Draws on *Amazing Cultivation Simulator* (Daoist *liubai* space, *guqin* harmonics, slow silk
//! swells), *Wandering Sword* (warm *G Zhi* canal melodies, *guzheng* arpeggios, martial *bo-gu*
//! & *dizi* combat), *Tale of Immortal* (soulful *A Yu* mountain *xiao* & sweeping *guazou*),
//! and classical *Gong-Shang-Jue-Zhi-Yu* *Qi-Cheng-Zhuan-He* composition craft.
//!
//! Pure deterministic Rust `f32` DSP with zero external crates and zero imports from `sim_core`.

use std::f32::consts::{PI, TAU};

pub const MUSIC_SAMPLE_RATE: u32 = 32_000;
const TAIL_SECS: f32 = 5.0;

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

    /// Uniform float in `[-1.0, 1.0]`.
    fn next_bipolar(&mut self) -> f32 {
        let v = (self.next_u32() as f64) / (u32::MAX as f64);
        (v * 2.0 - 1.0) as f32
    }

    /// Uniform float in `[0.0, 1.0]`.
    fn next_unit(&mut self) -> f32 {
        ((self.next_u32() as f64) / (u32::MAX as f64)) as f32
    }
}

struct StereoBuf {
    l: Vec<f32>,
    r: Vec<f32>,
}

impl StereoBuf {
    fn new(frames: usize) -> Self {
        Self {
            l: vec![0.0; frames],
            r: vec![0.0; frames],
        }
    }

    /// Mix a mono buffer with constant-power panning (`pan`: -1.0 left .. 0.0 center .. +1.0 right).
    fn mix_mono_panned(&mut self, start_sec: f32, samples: &[f32], gain: f32, pan: f32) {
        let start = (start_sec.max(0.0) * MUSIC_SAMPLE_RATE as f32) as usize;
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
}

#[inline]
fn note_hz(midi: f32) -> f32 {
    440.0 * 2.0_f32.powf((midi - 69.0) / 12.0)
}

#[inline]
fn soft_clip(x: f32) -> f32 {
    x.tanh()
}

/// First-order low-pass filter state.
#[derive(Clone, Copy, Default)]
struct OnePoleLp(f32);

impl OnePoleLp {
    #[inline]
    fn tick(&mut self, x: f32, alpha: f32) -> f32 {
        self.0 += (x - self.0) * alpha;
        self.0
    }
}

/// Simple second-order resonant bandpass filter (constant peak gain, stable for low/mid Q).
struct BiquadBp {
    b0: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl BiquadBp {
    fn new(center_hz: f32, q: f32) -> Self {
        let sr = MUSIC_SAMPLE_RATE as f32;
        let w0 = TAU * center_hz.clamp(40.0, sr * 0.42) / sr;
        let alpha = w0.sin() / (2.0 * q.max(0.3));
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b2: -alpha / a0,
            a1: (-2.0 * w0.cos()) / a0,
            a2: (1.0 - alpha) / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b2 * self.x2 - self.a1 * self.y1 - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// Fractional-delay circular line with linear interpolation for accurate tuning & smooth slides.
struct FracDelay {
    buf: Vec<f32>,
    write: usize,
}

impl FracDelay {
    fn new(max_len: usize) -> Self {
        Self {
            buf: vec![0.0; max_len.max(4)],
            write: 0,
        }
    }

    #[inline]
    fn read_frac(&self, delay_samples: f32) -> f32 {
        let n = self.buf.len() as f32;
        let d = delay_samples.clamp(1.0, n - 2.0);
        let rpos = (self.write as f32 - d + n) % n;
        let i0 = rpos.floor() as usize;
        let i1 = (i0 + 1) % self.buf.len();
        let frac = rpos - i0 as f32;
        self.buf[i0] * (1.0 - frac) + self.buf[i1] * frac
    }

    #[inline]
    fn push(&mut self, x: f32) {
        self.buf[self.write] = x;
        self.write = (self.write + 1) % self.buf.len();
    }
}

// ---------------------------------------------------------------------------
// 1. Six Expressive Traditional Instruments
// ---------------------------------------------------------------------------

#[allow(clippy::enum_variant_names)]
#[derive(Clone, Copy)]
enum GuqinStyle {
    /// Open resonant warm bass/mid string (*san-yin*).
    SanYin,
    /// Stopped sliding string (*an-yin*) with *chuo* upward glide & delayed *rou* vibrato.
    AnYin,
    /// Bell-like ethereal nodal harmonic (*fan-yin*) for *liubai* space.
    FanYin,
}

fn synth_guqin(
    freq: f32,
    dur: f32,
    style: GuqinStyle,
    slide_semis: f32,
    rng: &mut LcgRng,
) -> Vec<f32> {
    let sr = MUSIC_SAMPLE_RATE as f32;
    let n = (dur.max(0.1) * sr) as usize;
    let mut out = vec![0.0_f32; n];

    if matches!(style, GuqinStyle::FanYin) {
        let f_harm = freq * 2.0;
        let attack = (0.008 * sr) as usize;
        for (i, sample) in out.iter_mut().enumerate() {
            let t = i as f32 / sr;
            let env = (i as f32 / attack.max(1) as f32).min(1.0) * (-t * 1.45).exp();
            let s1 = (TAU * f_harm * t).sin() * 0.72;
            let s2 = (TAU * f_harm * 1.999 * t).sin() * 0.16 * (-t * 2.2).exp();
            let s3 = (TAU * f_harm * 3.001 * t).sin() * 0.06 * (-t * 3.8).exp();
            // Micro silk touch transient on the nodal harmonic.
            let touch = if i < (0.015 * sr) as usize {
                rng.next_bipolar() * (1.0 - i as f32 / (0.015 * sr)) * 0.04
            } else {
                0.0
            };
            let tail = ((n - i) as f32 / (0.08 * sr)).min(1.0);
            *sample = (s1 + s2 + s3 + touch) * env * tail * 0.65;
        }
        return out;
    }

    let base_freq = freq.max(55.0);
    let max_period = ((sr / (base_freq * 0.70)).ceil() as usize) + 8;
    let mut dl = FracDelay::new(max_period);
    let mut lp_loop = OnePoleLp::default();
    let mut lp_body = OnePoleLp::default();
    let mut body_res1 = BiquadBp::new(195.0, 2.2);
    let mut body_res2 = BiquadBp::new(435.0, 2.4);

    let exc_len = (sr / base_freq).round().max(8.0) as usize;
    let mut exc_lp = OnePoleLp::default();
    let mut exc = vec![0.0_f32; exc_len];
    for (i, e) in exc.iter_mut().enumerate() {
        let u = i as f32 / exc_len as f32;
        // Soft raised-cosine finger pluck profile + subtle silk friction noise.
        let cos_bump = (1.0 - (TAU * u).cos()) * 0.5 - 0.32;
        let nz = exc_lp.tick(rng.next_bipolar(), 0.28);
        *e = cos_bump * 0.85 + nz * 0.18;
    }

    let decay = match style {
        GuqinStyle::SanYin => 0.9980,
        GuqinStyle::AnYin => 0.9972,
        GuqinStyle::FanYin => 0.997,
    };
    let damp = match style {
        GuqinStyle::SanYin => 0.42,
        GuqinStyle::AnYin => 0.48,
        GuqinStyle::FanYin => 0.5,
    };
    let attack_len = (0.006 * sr) as usize;
    let tail_len = (0.12 * sr) as usize;
    let slide_dur = 0.13_f32;

    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / sr;
        let mut f_inst = base_freq;
        if matches!(style, GuqinStyle::AnYin) {
            if t < slide_dur && slide_semis.abs() > 0.01 {
                let u = t / slide_dur;
                let eased = 1.0 - (1.0 - u) * (1.0 - u);
                let semi_off = slide_semis * (1.0 - eased);
                f_inst *= 2.0_f32.powf(semi_off / 12.0);
            }
            if t > 0.22 {
                let vib_env = ((t - 0.22) / 0.25).min(1.0);
                let cents = (TAU * 4.3 * (t - 0.22)).sin() * 6.5 * vib_env;
                f_inst *= 2.0_f32.powf(cents / 1200.0);
            }
        }
        let d_len = (sr / f_inst).max(4.0) - 0.5;
        let delayed = dl.read_frac(d_len);
        let fb = lp_loop.tick(delayed, damp) * decay;
        let ex_s = if i < exc_len { exc[i] } else { 0.0 };
        dl.push(fb + ex_s * 0.72);

        // Subtle silk-finger slide scrape during chuo glide on AnYin.
        let slide_scrape = if matches!(style, GuqinStyle::AnYin) && t < slide_dur && slide_semis.abs() > 0.01 {
            let env_s = (1.0 - t / slide_dur) * (t / 0.015).min(1.0);
            rng.next_bipolar() * env_s * 0.018
        } else {
            0.0
        };

        let raw = delayed + slide_scrape;
        let body = body_res1.tick(raw) * 0.28 + body_res2.tick(raw) * 0.16;
        let warm = lp_body.tick(raw * 0.80 + body, 0.36);
        let atk = (i as f32 / attack_len.max(1) as f32).min(1.0);
        let tail = ((n - i) as f32 / tail_len.max(1) as f32).min(1.0);
        *sample = warm * atk * tail * 0.90;
    }
    out
}

#[allow(dead_code)]
fn synth_guzheng(freq: f32, dur: f32, bright: f32, rng: &mut LcgRng) -> Vec<f32> {
    let sr = MUSIC_SAMPLE_RATE as f32;
    let n = (dur.max(0.08) * sr) as usize;
    let mut out = vec![0.0_f32; n];
    let f = freq.max(82.0);
    let period = (sr / f).max(6.0);
    let mut dl = FracDelay::new(period.ceil() as usize + 8);
    let mut lp_loop = OnePoleLp::default();
    let mut res_low = BiquadBp::new(280.0, 2.0);
    let mut res_hi = BiquadBp::new(680.0, 2.2);

    let exc_len = period.round() as usize;
    let pick_shift = ((exc_len as f32 * 0.16).round() as usize).max(1);
    let mut raw_ex = vec![0.0_f32; exc_len];
    let mut ex_lp = OnePoleLp::default();
    for (i, e) in raw_ex.iter_mut().enumerate() {
        let u = i as f32 / exc_len as f32;
        let tri = 1.0 - 2.0 * (u - 0.5).abs();
        let nz = ex_lp.tick(rng.next_bipolar(), 0.45 + bright * 0.30);
        *e = tri * 0.55 + nz * (0.45 + bright * 0.18);
    }

    let decay = if f < 300.0 { 0.9974 } else { 0.9964 };
    let damp = (0.58 + bright * 0.24).clamp(0.45, 0.85);
    let tail_len = (0.09 * sr) as usize;

    for (i, sample) in out.iter_mut().enumerate() {
        let delayed = dl.read_frac(period - 0.5);
        let fb = lp_loop.tick(delayed, damp) * decay;
        let ex_s = if i < exc_len {
            let shifted = if i >= pick_shift { raw_ex[i - pick_shift] } else { 0.0 };
            (raw_ex[i] - 0.62 * shifted) * 0.72
        } else {
            0.0
        };
        dl.push(fb + ex_s);
        let t = i as f32 / sr;
        let body = res_low.tick(delayed) * 0.22 + res_hi.tick(delayed) * 0.18;
        let shimmer = (TAU * f * 2.0 * t).sin() * 0.045 * (-t * 4.5).exp();
        let tail = ((n - i) as f32 / tail_len.max(1) as f32).min(1.0);
        *sample = (delayed * 0.82 + body + shimmer) * tail * 0.76;
    }
    out
}

#[allow(dead_code, clippy::too_many_arguments)]
fn add_guzheng_guazou(
    buf: &mut StereoBuf,
    start_sec: f32,
    scale_midis: &[f32],
    ascending: bool,
    span_sec: f32,
    gain: f32,
    pan_start: f32,
    pan_end: f32,
    rng: &mut LcgRng,
) {
    let count = scale_midis.len();
    if count == 0 {
        return;
    }
    let step = span_sec / (count.max(2) - 1) as f32;
    for i in 0..count {
        let idx = if ascending { i } else { count - 1 - i };
        let u = i as f32 / (count.max(2) - 1) as f32;
        let midi = scale_midis[idx];
        let pan = pan_start + (pan_end - pan_start) * u;
        let note_dur = 1.45 + u * 0.55;
        let g = gain * (0.68 + 0.32 * (u * PI).sin().max(0.25));
        let jitter = (rng.next_unit() - 0.5) * 0.004;
        let s = synth_guzheng(note_hz(midi), note_dur, 0.38 + u * 0.22, rng);
        buf.mix_mono_panned((start_sec + i as f32 * step + jitter).max(0.0), &s, g, pan);
    }
}

fn synth_flute(
    freq: f32,
    dur: f32,
    is_dizi: bool,
    slide_from_semi: f32,
    rng: &mut LcgRng,
) -> Vec<f32> {
    let sr = MUSIC_SAMPLE_RATE as f32;
    let n = (dur.max(0.12) * sr) as usize;
    let mut out = vec![0.0_f32; n];
    let mut bp_breath = BiquadBp::new(if is_dizi { freq * 2.1 } else { freq * 1.65 }, 2.6);
    let mut lp_tone = OnePoleLp::default();
    let mut phase = 0.0_f32;
    let atk = if is_dizi { 0.075 } else { 0.13 };
    let rel = (dur * 0.26).clamp(0.12, 0.36);

    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / sr;
        let u = t / dur;
        // Human Qihou breath envelope with gentle mid-note swell.
        let env_atk = (t / atk).min(1.0).powf(0.85);
        let env_rel = ((dur - t) / rel).clamp(0.0, 1.0).powf(1.25);
        let arch = 0.86 + 0.18 * (PI * u).sin();
        let breath_env = env_atk * env_rel * arch;

        // Chinese yinyin slide-in & delayed organic vibrato.
        let mut f_inst = freq;
        if t < 0.095 && slide_from_semi.abs() > 0.01 {
            let su = t / 0.095;
            let eased = 1.0 - (1.0 - su) * (1.0 - su);
            f_inst *= 2.0_f32.powf(slide_from_semi * (1.0 - eased) / 12.0);
        }
        let mut amp_vib = 1.0_f32;
        if t > 0.25 {
            let ve = ((t - 0.25) / 0.22).min(1.0);
            let lfo = (TAU * (if is_dizi { 5.2 } else { 4.6 }) * (t - 0.25)).sin();
            let cents = lfo * (if is_dizi { 13.0 } else { 10.5 }) * ve;
            f_inst *= 2.0_f32.powf(cents / 1200.0);
            amp_vib = 1.0 + lfo * 0.055 * ve;
        }
        phase += TAU * f_inst / sr;

        let h1 = phase.sin();
        let h2 = (phase * 2.0).sin() * if is_dizi { 0.34 } else { 0.20 };
        let h3 = (phase * 3.0).sin() * if is_dizi { 0.14 } else { 0.055 };
        let mut tone = h1 + h2 + h3;
        if is_dizi {
            // Subtle dimo reed membrane harmonic shimmer on louder air peaks.
            let mem = (tone * breath_env).clamp(-1.0, 1.0);
            tone += mem * mem * mem * 0.20;
        }

        // Turbulent air chiff on attack + airy whisper underneath.
        let chiff = (1.0 - t / 0.11).clamp(0.0, 1.0);
        let breath_nz = bp_breath.tick(rng.next_bipolar());
        let nz_gain = (if is_dizi { 0.065 } else { 0.11 }) + chiff * (if is_dizi { 0.22 } else { 0.19 });

        let raw = tone * 0.56 * breath_env * amp_vib + breath_nz * nz_gain * breath_env;
        *sample = lp_tone.tick(raw, if is_dizi { 0.42 } else { 0.26 });
    }
    out
}

fn synth_silk_pad(freq: f32, dur: f32) -> Vec<f32> {
    let sr = MUSIC_SAMPLE_RATE as f32;
    let n = (dur.max(0.5) * sr) as usize;
    let mut out = vec![0.0_f32; n];
    let f1 = freq * 2.0_f32.powf(-3.5 / 1200.0);
    let f2 = freq * 2.0_f32.powf(3.5 / 1200.0);
    let mut lp1 = OnePoleLp::default();
    let mut lp2 = OnePoleLp::default();
    let fade = (dur * 0.32).clamp(0.6, 1.8);

    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / sr;
        let atk = (t / fade).min(1.0);
        let rel = ((dur - t) / fade).clamp(0.0, 1.0);
        let env = (atk * PI * 0.5).sin() * (rel * PI * 0.5).sin();
        let v1 = (TAU * f1 * t).sin() + 0.34 * (TAU * f1 * 2.0 * t).sin() + 0.14 * (TAU * f1 * 3.0 * t).sin();
        let v2 = (TAU * f2 * t).sin() + 0.32 * (TAU * f2 * 2.0 * t).sin() + 0.12 * (TAU * f2 * 3.0 * t).sin();
        let bow = 1.0 + (TAU * 0.35 * t).sin() * 0.06;
        let s = (v1 + v2) * 0.26 * env * bow;
        let w1 = lp1.tick(s, 0.22);
        *sample = lp2.tick(w1, 0.20);
    }
    out
}

fn synth_temple_bell(freq: f32, dur: f32) -> Vec<f32> {
    let sr = MUSIC_SAMPLE_RATE as f32;
    let n = (dur.max(0.5) * sr) as usize;
    let mut out = vec![0.0_f32; n];
    let atk = (0.004 * sr) as usize;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / sr;
        let env_atk = (i as f32 / atk.max(1) as f32).min(1.0);
        let s = (TAU * freq * t).sin() * 0.44 * (-t * 0.72).exp()
            + (TAU * (freq * 1.004) * t).sin() * 0.26 * (-t * 0.85).exp()
            + (TAU * (freq * 2.0) * t).sin() * 0.20 * (-t * 1.45).exp()
            + (TAU * (freq * 2.756) * t).sin() * 0.12 * (-t * 2.1).exp()
            + (TAU * (freq * 4.07) * t).sin() * 0.06 * (-t * 3.2).exp();
        let tail = ((n - i) as f32 / (0.15 * sr)).min(1.0);
        *sample = s * env_atk * tail * 0.78;
    }
    out
}

#[allow(dead_code)]
fn synth_jade_chime(freq: f32, dur: f32) -> Vec<f32> {
    let sr = MUSIC_SAMPLE_RATE as f32;
    let n = (dur.max(0.2) * sr) as usize;
    let mut out = vec![0.0_f32; n];
    let atk = (0.002 * sr) as usize;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / sr;
        let env_atk = (i as f32 / atk.max(1) as f32).min(1.0);
        let s = (TAU * freq * t).sin() * 0.52 * (-t * 2.1).exp()
            + (TAU * (freq * 2.003) * t).sin() * 0.22 * (-t * 3.4).exp()
            + (TAU * (freq * 3.89) * t).sin() * 0.08 * (-t * 6.5).exp();
        let tail = ((n - i) as f32 / (0.08 * sr)).min(1.0);
        *sample = s * env_atk * tail * 0.58;
    }
    out
}

#[allow(dead_code)]
fn synth_muyu(freq: f32, dur: f32) -> Vec<f32> {
    let sr = MUSIC_SAMPLE_RATE as f32;
    let n = (dur.max(0.05) * sr) as usize;
    let mut out = vec![0.0_f32; n];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / sr;
        let s = (TAU * freq * t).sin() * 0.72 * (-t * 26.0).exp()
            + (TAU * freq * 1.48 * t).sin() * 0.28 * (-t * 38.0).exp();
        let atk = (t / 0.002).min(1.0);
        *sample = s * atk * 0.65;
    }
    out
}

fn synth_bogu(base_hz: f32, dur: f32, rng: &mut LcgRng) -> Vec<f32> {
    let sr = MUSIC_SAMPLE_RATE as f32;
    let n = (dur.max(0.12) * sr) as usize;
    let mut out = vec![0.0_f32; n];
    let mut phase = 0.0_f32;
    let mut lp = OnePoleLp::default();
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / sr;
        let f_inst = base_hz * (0.54 + 0.46 * (-t * 14.0).exp());
        phase += TAU * f_inst / sr;
        let body = phase.sin() * (-t * 5.2).exp() * 0.85;
        let mallet = lp.tick(rng.next_bipolar(), 0.22) * (-t * 32.0).exp() * 0.35;
        let atk = (t / 0.003).min(1.0);
        *sample = soft_clip((body + mallet) * 1.15) * atk * 0.85;
    }
    out
}

// ---------------------------------------------------------------------------
// 2. Stereo Hall Reverb & Seamless Tail-Folding Mastering
// ---------------------------------------------------------------------------

struct Comb {
    buf: Vec<f32>,
    idx: usize,
    lp: f32,
}

impl Comb {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(8)],
            idx: 0,
            lp: 0.0,
        }
    }

    #[inline]
    fn tick(&mut self, x: f32, decay: f32, damp: f32) -> f32 {
        let out = self.buf[self.idx];
        self.lp = out * (1.0 - damp) + self.lp * damp;
        self.buf[self.idx] = x + self.lp * decay;
        self.idx = (self.idx + 1) % self.buf.len();
        out
    }
}

struct Allpass {
    buf: Vec<f32>,
    idx: usize,
}

impl Allpass {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(8)],
            idx: 0,
        }
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let buf_out = self.buf[self.idx];
        let y = -x + buf_out;
        self.buf[self.idx] = x + buf_out * 0.5;
        self.idx = (self.idx + 1) % self.buf.len();
        y
    }
}

fn apply_stereo_reverb(buf: &mut StereoBuf, wet: f32, decay: f32, damp: f32) {
    let n = buf.l.len();
    // Asymmetric prime early reflections (scaled for 32 kHz).
    let er_l = [(541usize, 0.24_f32), (1097, 0.16), (1901, 0.10)];
    let er_r = [(673usize, 0.24_f32), (1249, 0.16), (2083, 0.10)];

    // Classic Schroeder/Freeverb-inspired offset prime comb lengths at 32 kHz.
    let mut combs_l = [
        Comb::new(1559),
        Comb::new(1723),
        Comb::new(1933),
        Comb::new(2137),
    ];
    let mut combs_r = [
        Comb::new(1607),
        Comb::new(1777),
        Comb::new(1987),
        Comb::new(2203),
    ];
    let mut ap_l = [Allpass::new(347), Allpass::new(197)];
    let mut ap_r = [Allpass::new(389), Allpass::new(229)];

    let dry = (1.0 - wet * 0.42).clamp(0.45, 1.0);
    let mut rev_l = vec![0.0_f32; n];
    let mut rev_r = vec![0.0_f32; n];

    for i in 0..n {
        let in_l = buf.l[i];
        let in_r = buf.r[i];
        let mut early_l = 0.0;
        for &(d, g) in &er_l {
            if i >= d {
                early_l += buf.l[i - d] * g;
            }
        }
        let mut early_r = 0.0;
        for &(d, g) in &er_r {
            if i >= d {
                early_r += buf.r[i - d] * g;
            }
        }
        let cross_l = (in_l * 0.80 + in_r * 0.20) * 0.50;
        let cross_r = (in_r * 0.80 + in_l * 0.20) * 0.50;
        let mut sum_l = 0.0;
        let mut sum_r = 0.0;
        for c in &mut combs_l {
            sum_l += c.tick(cross_l, decay, damp);
        }
        for c in &mut combs_r {
            sum_r += c.tick(cross_r, decay, damp);
        }
        let mut wl = sum_l * 0.26 + early_l;
        let mut wr = sum_r * 0.26 + early_r;
        for a in &mut ap_l {
            wl = a.tick(wl);
        }
        for a in &mut ap_r {
            wr = a.tick(wr);
        }
        rev_l[i] = wl;
        rev_r[i] = wr;
    }

    for i in 0..n {
        buf.l[i] = buf.l[i] * dry + rev_l[i] * wet;
        buf.r[i] = buf.r[i] * dry + rev_r[i] * wet;
    }
}

fn finalize_loop_pcm(buf: StereoBuf, loop_secs: f32, target_rms: f32) -> Vec<u8> {
    let sr = MUSIC_SAMPLE_RATE as usize;
    let loop_len = (loop_secs * sr as f32).round() as usize;
    let mut l = vec![0.0_f32; loop_len];
    let mut r = vec![0.0_f32; loop_len];

    // Copy core loop.
    let copy_n = loop_len.min(buf.l.len());
    l[..copy_n].copy_from_slice(&buf.l[..copy_n]);
    r[..copy_n].copy_from_slice(&buf.r[..copy_n]);

    // Seamless tail-fold: wrap reverb tail back onto the opening seconds.
    if buf.l.len() > loop_len {
        let tail_len = (buf.l.len() - loop_len).min(loop_len);
        for i in 0..tail_len {
            l[i] += buf.l[loop_len + i];
            r[i] += buf.r[loop_len + i];
        }
    }

    // Gentle 28 Hz DC blocker high-pass.
    let r_dc = 1.0 - (TAU * 28.0 / sr as f32);
    let (mut xl1, mut yl1, mut xr1, mut yr1) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
    for i in 0..loop_len {
        let xl = l[i];
        let yl = xl - xl1 + r_dc * yl1;
        xl1 = xl;
        yl1 = yl;
        l[i] = yl;

        let xr = r[i];
        let yr = xr - xr1 + r_dc * yr1;
        xr1 = xr;
        yr1 = yr;
        r[i] = yr;
    }

    // Normalize to balanced target RMS with soft tanh ceiling (<= 0.90).
    let mut sum_sq = 0.0_f64;
    for i in 0..loop_len {
        sum_sq += (l[i] as f64) * (l[i] as f64) + (r[i] as f64) * (r[i] as f64);
    }
    let cur_rms = (sum_sq / (loop_len.max(1) * 2) as f64).sqrt() as f32;
    let gain = if cur_rms > 1e-4 {
        (target_rms / cur_rms).clamp(0.15, 6.0)
    } else {
        1.0
    };
    for i in 0..loop_len {
        l[i] = soft_clip(l[i] * gain * 1.05) * 0.90;
        r[i] = soft_clip(r[i] * gain * 1.05) * 0.90;
    }

    // Smooth 16ms raised-cosine wrap seam so l[loop_len - 1] -> l[0] is clickless.
    let seam = (0.016 * sr as f32) as usize;
    if seam > 2 && seam * 2 < loop_len {
        let mid_l = 0.5 * (l[loop_len - 1] + l[0]);
        let mid_r = 0.5 * (r[loop_len - 1] + r[0]);
        for i in 0..seam {
            let u = (i + 1) as f32 / seam as f32;
            let k = 0.5 * (1.0 - (PI * u).cos());
            let ti = loop_len - seam + i;
            l[ti] = l[ti] * (1.0 - k) + mid_l * k;
            r[ti] = r[ti] * (1.0 - k) + mid_r * k;
            let f = 0.5 * (1.0 + (PI * u).cos());
            l[i] = l[i] * (1.0 - f) + mid_l * f;
            r[i] = r[i] * (1.0 - f) + mid_r * f;
        }
    }

    // Pack interleaved stereo little-endian 16-bit PCM.
    let mut pcm = Vec::with_capacity(loop_len * 4);
    for i in 0..loop_len {
        let sl = (l[i].clamp(-1.0, 1.0) * 32767.0) as i16;
        let sr_i = (r[i].clamp(-1.0, 1.0) * 32767.0) as i16;
        pcm.extend_from_slice(&sl.to_le_bytes());
        pcm.extend_from_slice(&sr_i.to_le_bytes());
    }
    pcm
}

// ---------------------------------------------------------------------------
// 3. Seven Composed Multi-Section Tracks (Qi -> Cheng -> Zhuan -> He)
// ---------------------------------------------------------------------------

fn place_guqin(
    buf: &mut StereoBuf,
    rng: &mut LcgRng,
    t: f32,
    midi: f32,
    dur: f32,
    style: GuqinStyle,
    slide: f32,
    gain: f32,
    pan: f32,
) {
    let s = synth_guqin(note_hz(midi), dur, style, slide, rng);
    buf.mix_mono_panned(t, &s, gain, pan);
}

#[allow(dead_code, clippy::too_many_arguments)]
fn place_guzheng(
    buf: &mut StereoBuf,
    rng: &mut LcgRng,
    t: f32,
    midi: f32,
    dur: f32,
    bright: f32,
    gain: f32,
    pan: f32,
) {
    let s = synth_guzheng(note_hz(midi), dur, bright, rng);
    buf.mix_mono_panned(t, &s, gain, pan);
}

fn place_flute(
    buf: &mut StereoBuf,
    rng: &mut LcgRng,
    t: f32,
    midi: f32,
    dur: f32,
    is_dizi: bool,
    slide: f32,
    gain: f32,
    pan: f32,
) {
    let s = synth_flute(note_hz(midi), dur, is_dizi, slide, rng);
    buf.mix_mono_panned(t, &s, gain, pan);
}

fn place_pad(buf: &mut StereoBuf, t: f32, midi: f32, dur: f32, gain: f32, pan: f32) {
    let s = synth_silk_pad(note_hz(midi), dur);
    buf.mix_mono_panned(t, &s, gain, pan);
}

/// *Clouds Over Jade Peak* (`title`, 36s, D Gong / Yu contemplative majesty).
#[allow(dead_code)]
fn compose_title() -> Vec<u8> {
    let loop_secs = 36.0;
    let mut buf = StereoBuf::new(((loop_secs + TAIL_SECS) * MUSIC_SAMPLE_RATE as f32) as usize);
    let mut rng = LcgRng::new(1001);

    let d_scale = [50.0, 52.0, 55.0, 57.0, 59.0, 62.0, 64.0, 67.0, 69.0, 71.0, 74.0, 76.0];
    // Warm wide silk fifth drones cycling across Qi -> Cheng -> Zhuan -> He.
    place_pad(&mut buf, 0.0, 38.0, 12.5, 0.30, -0.25);
    place_pad(&mut buf, 0.0, 45.0, 12.5, 0.22, 0.25);
    place_pad(&mut buf, 11.0, 43.0, 10.5, 0.28, -0.30);
    place_pad(&mut buf, 11.0, 50.0, 10.5, 0.20, 0.30);
    place_pad(&mut buf, 20.0, 47.0, 9.0, 0.32, -0.28);
    place_pad(&mut buf, 20.0, 54.0, 9.0, 0.22, 0.28);
    place_pad(&mut buf, 27.5, 38.0, 9.5, 0.30, -0.22);
    place_pad(&mut buf, 27.5, 45.0, 9.5, 0.22, 0.22);

    // Opening bronze temple bell & ascending guzheng guazou sweep (Qi).
    let bell1 = synth_temple_bell(note_hz(38.0), 7.5);
    buf.mix_mono_panned(0.05, &bell1, 0.34, -0.15);
    add_guzheng_guazou(&mut buf, 0.3, &d_scale, true, 1.35, 0.16, -0.65, 0.60, &mut rng);

    // Guqin SanYin & FanYin frame establishing open mountain air.
    let qin_bass = [
        (0.0, 38.0, 4.5, GuqinStyle::SanYin, 0.0),
        (4.5, 45.0, 4.2, GuqinStyle::SanYin, 0.0),
        (9.0, 43.0, 4.5, GuqinStyle::SanYin, 0.0),
        (13.5, 40.0, 4.2, GuqinStyle::SanYin, 0.0),
        (18.0, 47.0, 4.5, GuqinStyle::SanYin, 0.0),
        (22.5, 45.0, 4.0, GuqinStyle::SanYin, 0.0),
        (27.0, 43.0, 4.5, GuqinStyle::SanYin, 0.0),
        (31.5, 38.0, 4.8, GuqinStyle::SanYin, 0.0),
    ];
    for (t, m, d, st, sl) in qin_bass {
        place_guqin(&mut buf, &mut rng, t, m, d, st, sl, 0.42, -0.28);
    }

    // Main Xiao melody (Qi -> Cheng -> Zhuan -> He).
    let xiao_melody = [
        // Qi: hesitant awakening above mist
        (2.4, 69.0, 2.2, -2.0), (4.8, 71.0, 1.4, 0.0), (6.4, 74.0, 2.6, -2.0),
        // Cheng: graceful descent & call
        (9.8, 71.0, 1.6, 0.0), (11.6, 69.0, 1.5, 0.0), (13.3, 67.0, 2.4, 2.0),
        (16.0, 64.0, 1.8, 0.0), (17.9, 62.0, 1.6, -2.0),
        // Zhuan: soaring cloud-sea lift
        (19.9, 69.0, 1.8, -2.0), (21.9, 74.0, 2.2, -2.0), (24.3, 76.0, 2.8, -2.0),
        (27.2, 74.0, 1.5, 0.0),
        // He: return home to quiet Jade Peak
        (28.9, 71.0, 1.8, 0.0), (30.8, 69.0, 1.8, 0.0), (32.8, 62.0, 2.9, 2.0),
    ];
    for (t, m, d, sl) in xiao_melody {
        place_flute(&mut buf, &mut rng, t, m, d, false, sl, 0.34, 0.14);
    }

    // Answering Guqin AnYin slides & shimmering FanYin harmonics.
    let qin_replies = [
        (5.5, 62.0, 2.2, GuqinStyle::AnYin, -2.0, 0.28, 0.34),
        (8.4, 69.0, 3.0, GuqinStyle::FanYin, 0.0, 0.26, 0.45),
        (14.8, 59.0, 2.1, GuqinStyle::AnYin, -2.0, 0.26, -0.35),
        (18.8, 62.0, 2.8, GuqinStyle::FanYin, 0.0, 0.26, 0.48),
        (25.4, 69.0, 2.8, GuqinStyle::FanYin, 0.0, 0.28, -0.45),
        (30.0, 62.0, 2.2, GuqinStyle::AnYin, 2.0, 0.26, 0.32),
        (33.4, 62.0, 3.0, GuqinStyle::FanYin, 0.0, 0.26, 0.42),
    ];
    for (t, m, d, st, sl, g, pan) in qin_replies {
        place_guqin(&mut buf, &mut rng, t, m, d, st, sl, g, pan);
    }

    // Midpoint cascading waterfall guazou & ending return sweep + jade chimes.
    add_guzheng_guazou(&mut buf, 18.9, &d_scale, true, 1.15, 0.15, -0.55, 0.62, &mut rng);
    add_guzheng_guazou(&mut buf, 34.1, &d_scale, false, 1.45, 0.14, 0.62, -0.60, &mut rng);
    for (t, m, pan) in [(8.9, 74.0, 0.55), (19.6, 81.0, -0.50), (26.4, 79.0, 0.48), (34.4, 74.0, -0.42)] {
        let ch = synth_jade_chime(note_hz(m), 2.4);
        buf.mix_mono_panned(t, &ch, 0.14, pan);
    }
    let bell2 = synth_temple_bell(note_hz(45.0), 6.5);
    buf.mix_mono_panned(19.6, &bell2, 0.20, 0.18);

    apply_stereo_reverb(&mut buf, 0.42, 0.84, 0.34);
    finalize_loop_pcm(buf, loop_secs, 0.165)
}

/// *Lanterns by Green Bamboo Canal* (`peaceful`, 32s, G Zhi warm town folk).
#[allow(dead_code)]
fn compose_peaceful() -> Vec<u8> {
    let loop_secs = 32.0;
    let mut buf = StereoBuf::new(((loop_secs + TAIL_SECS) * MUSIC_SAMPLE_RATE as f32) as usize);
    let mut rng = LcgRng::new(2002);

    let g_scale = [55.0, 57.0, 59.0, 62.0, 64.0, 67.0, 69.0, 71.0, 74.0, 76.0];
    let beat = 0.5_f32; // 120 BPM relaxed eighths/quarters feel

    // Gentle sunlit Guzheng water arpeggio ostinato across 16 bars.
    let bar_roots: [f32; 8] = [43.0, 48.0, 45.0, 43.0, 43.0, 50.0, 48.0, 43.0];
    let arp_offsets = [0.0, 7.0, 12.0, 16.0, 12.0, 7.0, 14.0, 12.0];
    for (bar, &root) in bar_roots.iter().enumerate() {
        let base_t = bar as f32 * 4.0;
        // Warm Guqin bass pulse on bar downbeat and beat 3.
        place_guqin(&mut buf, &mut rng, base_t, root, 2.2, GuqinStyle::SanYin, 0.0, 0.34, -0.32);
        place_guqin(&mut buf, &mut rng, base_t + 2.0, root + 7.0, 1.8, GuqinStyle::SanYin, 0.0, 0.24, -0.24);
        // Gentle muyu wooden heartbeat.
        let m1 = synth_muyu(note_hz(79.0), 0.14);
        buf.mix_mono_panned(base_t + 1.0, &m1, 0.09, 0.50);
        let m2 = synth_muyu(note_hz(84.0), 0.12);
        buf.mix_mono_panned(base_t + 3.0, &m2, 0.07, 0.55);

        for (k, &off) in arp_offsets.iter().enumerate() {
            let pan = if k % 2 == 0 { 0.36 } else { -0.18 };
            let g = if k == 0 { 0.22 } else { 0.14 };
            place_guzheng(&mut buf, &mut rng, base_t + k as f32 * beat, root + off, 1.25, 0.34, g, pan);
        }
    }

    // Soft silk warmth underneath the bridge.
    place_pad(&mut buf, 12.0, 43.0, 10.5, 0.18, -0.20);
    place_pad(&mut buf, 22.0, 48.0, 9.5, 0.16, 0.22);

    // Lyrical Dizi / Xiao call-and-response town theme.
    let flute_lines = [
        (1.0, 67.0, 1.2, false, -2.0), (2.4, 69.0, 0.9, false, 0.0), (3.5, 71.0, 1.5, false, -2.0),
        (5.4, 74.0, 1.6, false, -2.0), (7.2, 71.0, 1.0, false, 0.0), (8.4, 69.0, 1.4, false, 0.0),
        (10.1, 67.0, 1.6, false, 2.0), (12.2, 64.0, 1.3, false, 0.0), (13.8, 67.0, 1.8, false, -2.0),
        // Brighter Dizi Cheng/Zhuan answer
        (16.8, 74.0, 1.2, true, -2.0), (18.2, 76.0, 1.1, true, 0.0), (19.5, 79.0, 1.9, true, -2.0),
        (21.8, 76.0, 1.2, true, 0.0), (23.2, 74.0, 1.4, true, 0.0), (24.9, 71.0, 1.3, true, 0.0),
        // Gentle Xiao He cadence
        (26.6, 69.0, 1.5, false, 0.0), (28.3, 67.0, 2.6, false, -2.0),
    ];
    for (t, m, d, dizi, sl) in flute_lines {
        place_flute(&mut buf, &mut rng, t, m, d, dizi, sl, if dizi { 0.23 } else { 0.28 }, 0.16);
    }

    // Sparkling Guzheng guazou transition sweeps.
    add_guzheng_guazou(&mut buf, 15.2, &g_scale, true, 0.95, 0.13, -0.50, 0.55, &mut rng);
    add_guzheng_guazou(&mut buf, 30.8, &g_scale, false, 1.05, 0.12, 0.52, -0.45, &mut rng);

    apply_stereo_reverb(&mut buf, 0.34, 0.78, 0.38);
    finalize_loop_pcm(buf, loop_secs, 0.15)
}

/// *Misty Passes of the Jianghu* (`wilderness`, 36s, A Yu mode spacious mountain road).
#[allow(dead_code)]
fn compose_wilderness() -> Vec<u8> {
    let loop_secs = 36.0;
    let mut buf = StereoBuf::new(((loop_secs + TAIL_SECS) * MUSIC_SAMPLE_RATE as f32) as usize);
    let mut rng = LcgRng::new(3003);

    let a_scale = [52.0, 55.0, 57.0, 60.0, 62.0, 64.0, 67.0, 69.0, 72.0, 74.0];

    // Spacious wind-swept silk fifths (lots of liubai breathing room).
    place_pad(&mut buf, 0.0, 45.0, 13.0, 0.22, -0.35);
    place_pad(&mut buf, 12.0, 40.0, 11.0, 0.20, 0.32);
    place_pad(&mut buf, 22.5, 48.0, 12.0, 0.24, -0.26);

    // Sparse, earthy Guqin SanYin & sliding AnYin answers.
    let qin_notes = [
        (0.2, 45.0, 4.6, GuqinStyle::SanYin, 0.0, 0.44, -0.30),
        (3.4, 52.0, 3.2, GuqinStyle::AnYin, -2.0, 0.32, 0.28),
        (7.5, 43.0, 4.2, GuqinStyle::SanYin, 0.0, 0.40, -0.34),
        (11.4, 57.0, 3.0, GuqinStyle::FanYin, 0.0, 0.28, 0.48),
        (15.2, 40.0, 4.8, GuqinStyle::SanYin, 0.0, 0.42, -0.28),
        (19.6, 55.0, 3.1, GuqinStyle::AnYin, 2.0, 0.30, 0.32),
        (23.5, 48.0, 4.4, GuqinStyle::SanYin, 0.0, 0.38, -0.26),
        (27.8, 52.0, 3.6, GuqinStyle::AnYin, -2.0, 0.32, 0.30),
        (31.8, 45.0, 4.4, GuqinStyle::SanYin, 0.0, 0.42, -0.30),
        (34.2, 64.0, 2.8, GuqinStyle::FanYin, 0.0, 0.24, 0.44),
    ];
    for (t, m, d, st, sl, g, pan) in qin_notes {
        place_guqin(&mut buf, &mut rng, t, m, d, st, sl, g, pan);
    }

    // Soulful solitary Xiao mountain theme (Tale of Immortal vibe).
    let xiao = [
        (2.0, 69.0, 2.6, -2.0), (5.2, 72.0, 1.8, 0.0), (7.3, 67.0, 2.4, 2.0),
        (12.6, 64.0, 2.8, -2.0), (15.8, 67.0, 1.9, 0.0), (18.0, 69.0, 2.7, -2.0),
        (23.0, 74.0, 2.2, -2.0), (25.5, 72.0, 1.8, 0.0), (27.6, 69.0, 2.4, 2.0),
        (30.4, 64.0, 2.6, 0.0), (33.1, 69.0, 2.5, -2.0),
    ];
    for (t, m, d, sl) in xiao {
        place_flute(&mut buf, &mut rng, t, m, d, false, sl, 0.36, 0.16);
    }

    // Two gentle wind-like Guzheng guazou sweeps.
    add_guzheng_guazou(&mut buf, 10.6, &a_scale, true, 1.25, 0.13, -0.58, 0.52, &mut rng);
    add_guzheng_guazou(&mut buf, 21.6, &a_scale, false, 1.15, 0.12, 0.54, -0.52, &mut rng);

    apply_stereo_reverb(&mut buf, 0.44, 0.85, 0.33);
    finalize_loop_pcm(buf, loop_secs, 0.145)
}

/// *Incense at the Mountain Gate* (`sect`, 36s, D Gong/Shang Daoist stillness, ACS vibe).
#[allow(dead_code)]
fn compose_sect() -> Vec<u8> {
    let loop_secs = 36.0;
    let mut buf = StereoBuf::new(((loop_secs + TAIL_SECS) * MUSIC_SAMPLE_RATE as f32) as usize);
    let mut rng = LcgRng::new(4004);

    // Distant resonant temple bells marking meditative cycles.
    for (t, m, pan) in [(0.1, 38.0, -0.22), (18.0, 45.0, 0.24)] {
        let b = synth_temple_bell(note_hz(m), 8.0);
        buf.mix_mono_panned(t, &b, 0.28, pan);
    }
    // Slow meditative Muyu woodblock cadence.
    for k in 0..9 {
        let t = 2.0 + k as f32 * 3.8;
        let my = synth_muyu(note_hz(if k % 3 == 0 { 74.0 } else { 79.0 }), 0.18);
        buf.mix_mono_panned(t, &my, 0.085, 0.46);
    }

    // Ultra-calm silk bed.
    place_pad(&mut buf, 0.0, 38.0, 17.5, 0.20, -0.25);
    place_pad(&mut buf, 17.0, 45.0, 17.5, 0.20, 0.25);

    // Resonant Guqin dialogue with generous crystalline FanYin harmonics.
    let qin = [
        (0.8, 50.0, 4.2, GuqinStyle::SanYin, 0.0, 0.40, -0.25),
        (4.0, 57.0, 3.8, GuqinStyle::FanYin, 0.0, 0.30, 0.42),
        (7.8, 52.0, 3.8, GuqinStyle::AnYin, -2.0, 0.34, -0.32),
        (11.4, 62.0, 3.6, GuqinStyle::FanYin, 0.0, 0.30, 0.48),
        (15.2, 45.0, 4.4, GuqinStyle::SanYin, 0.0, 0.40, -0.28),
        (19.2, 59.0, 3.8, GuqinStyle::AnYin, 2.0, 0.32, 0.30),
        (23.2, 69.0, 3.4, GuqinStyle::FanYin, 0.0, 0.28, -0.46),
        (26.6, 55.0, 4.0, GuqinStyle::SanYin, 0.0, 0.38, -0.24),
        (30.6, 57.0, 3.6, GuqinStyle::AnYin, -2.0, 0.32, 0.28),
        (33.2, 62.0, 3.8, GuqinStyle::FanYin, 0.0, 0.28, 0.42),
    ];
    for (t, m, d, st, sl, g, pan) in qin {
        place_guqin(&mut buf, &mut rng, t, m, d, st, sl, g, pan);
    }

    // Floating sparse Xiao phrases (never crowded).
    let xiao = [
        (5.6, 62.0, 3.0, -2.0), (9.2, 67.0, 2.8, 0.0),
        (20.6, 69.0, 3.2, -2.0), (24.4, 64.0, 2.8, 2.0),
        (28.8, 62.0, 3.6, 0.0),
    ];
    for (t, m, d, sl) in xiao {
        place_flute(&mut buf, &mut rng, t, m, d, false, sl, 0.29, 0.12);
    }

    // Subtle stone jade chimes.
    for (t, m, pan) in [(12.8, 74.0, -0.45), (27.8, 76.0, 0.45)] {
        let ch = synth_jade_chime(note_hz(m), 2.8);
        buf.mix_mono_panned(t, &ch, 0.12, pan);
    }

    apply_stereo_reverb(&mut buf, 0.48, 0.87, 0.36);
    finalize_loop_pcm(buf, loop_secs, 0.140)
}

/// *Echoes of the Sunken Vault* (`dungeon`, 32s, D Yu + brooding *bian-zhi* tones).
fn compose_dungeon() -> Vec<u8> {
    let loop_secs = 32.0;
    let mut buf = StereoBuf::new(((loop_secs + TAIL_SECS) * MUSIC_SAMPLE_RATE as f32) as usize);
    let mut rng = LcgRng::new(5005);

    // Dark subterranean silk pedal.
    place_pad(&mut buf, 0.0, 38.0, 16.5, 0.26, -0.25);
    place_pad(&mut buf, 15.0, 41.0, 16.0, 0.24, 0.25);

    // Distant slow Bo-gu heartbeat.
    for (t, hz, g) in [
        (0.0, 72.0, 0.34), (4.0, 68.0, 0.22), (8.0, 72.0, 0.32), (12.0, 68.0, 0.24),
        (16.0, 72.0, 0.36), (20.0, 68.0, 0.22), (24.0, 74.0, 0.32), (28.0, 68.0, 0.26),
    ] {
        let d = synth_bogu(hz, 0.55, &mut rng);
        buf.mix_mono_panned(t, &d, g, -0.10);
    }

    // Deep ominous Guqin open bass + eerie sliding notes & chilling FanYin overtones.
    let qin = [
        (0.4, 38.0, 5.2, GuqinStyle::SanYin, 0.0, 0.46, -0.35),
        (5.2, 41.0, 4.0, GuqinStyle::AnYin, -1.0, 0.38, 0.30),
        (9.8, 36.0, 4.8, GuqinStyle::SanYin, 0.0, 0.44, -0.30),
        (14.0, 65.0, 3.2, GuqinStyle::FanYin, 0.0, 0.24, 0.55),
        (17.2, 38.0, 5.0, GuqinStyle::SanYin, 0.0, 0.46, -0.35),
        (22.4, 44.0, 3.8, GuqinStyle::AnYin, 1.0, 0.34, 0.34),
        (26.6, 41.0, 4.6, GuqinStyle::SanYin, 0.0, 0.40, -0.28),
        (29.8, 62.0, 3.0, GuqinStyle::FanYin, 0.0, 0.22, -0.52),
    ];
    for (t, m, d, st, sl, g, pan) in qin {
        place_guqin(&mut buf, &mut rng, t, m, d, st, sl, g, pan);
    }

    // Haunting hollow Xiao cries echoing across the vault.
    let xiao = [
        (2.8, 62.0, 3.2, -1.0), (6.8, 65.0, 2.8, -2.0),
        (11.6, 60.0, 3.2, 1.0), (19.0, 62.0, 3.4, -2.0),
        (23.6, 68.0, 2.6, -1.0), (27.4, 62.0, 3.6, 2.0),
    ];
    for (t, m, d, sl) in xiao {
        place_flute(&mut buf, &mut rng, t, m, d, false, sl, 0.30, 0.20);
    }

    let bell = synth_temple_bell(note_hz(33.0), 7.5);
    buf.mix_mono_panned(15.8, &bell, 0.24, 0.25);

    apply_stereo_reverb(&mut buf, 0.52, 0.89, 0.42);
    finalize_loop_pcm(buf, loop_secs, 0.145)
}

/// *Palace of the Thirty-Three Heavens* (`celestial`, 36s, G Gong luminous Lydian).
#[allow(dead_code)]
fn compose_celestial() -> Vec<u8> {
    let loop_secs = 36.0;
    let mut buf = StereoBuf::new(((loop_secs + TAIL_SECS) * MUSIC_SAMPLE_RATE as f32) as usize);
    let mut rng = LcgRng::new(6006);

    let cel_scale = [55.0, 57.0, 59.0, 61.0, 62.0, 64.0, 67.0, 69.0, 71.0, 74.0, 76.0, 79.0];

    // Luminous wide silk fifth clouds.
    place_pad(&mut buf, 0.0, 43.0, 14.0, 0.26, -0.35);
    place_pad(&mut buf, 0.0, 50.0, 14.0, 0.22, 0.35);
    place_pad(&mut buf, 12.5, 47.0, 12.0, 0.26, -0.30);
    place_pad(&mut buf, 12.5, 54.0, 12.0, 0.20, 0.30);
    place_pad(&mut buf, 23.0, 48.0, 13.0, 0.26, -0.32);
    place_pad(&mut buf, 23.0, 55.0, 13.0, 0.20, 0.32);

    // Cascading Guzheng arpeggio sparkles & wide guazou waves.
    add_guzheng_guazou(&mut buf, 0.2, &cel_scale, true, 1.4, 0.16, -0.68, 0.68, &mut rng);
    add_guzheng_guazou(&mut buf, 12.2, &cel_scale, true, 1.3, 0.15, 0.64, -0.64, &mut rng);
    add_guzheng_guazou(&mut buf, 23.4, &cel_scale, true, 1.35, 0.16, -0.66, 0.66, &mut rng);
    add_guzheng_guazou(&mut buf, 34.0, &cel_scale, false, 1.5, 0.14, 0.65, -0.65, &mut rng);

    let shimmer_notes = [
        (3.0, 67.0), (5.0, 71.0), (7.0, 74.0), (9.0, 79.0),
        (15.2, 69.0), (17.2, 74.0), (19.2, 78.0), (21.2, 81.0),
        (26.4, 71.0), (28.4, 74.0), (30.4, 79.0), (32.4, 74.0),
    ];
    for (idx, (t, m)) in shimmer_notes.into_iter().enumerate() {
        let pan = if idx % 2 == 0 { 0.48 } else { -0.48 };
        let ch = synth_jade_chime(note_hz(m), 3.0);
        buf.mix_mono_panned(t, &ch, 0.16, pan);
        place_guqin(&mut buf, &mut rng, t + 0.5, m - 12.0, 3.0, GuqinStyle::FanYin, 0.0, 0.22, -pan * 0.8);
    }

    // Radiant soaring Dizi melody.
    let dizi = [
        (2.2, 74.0, 2.2, -2.0), (4.6, 76.0, 1.8, 0.0), (6.6, 79.0, 2.6, -2.0),
        (9.6, 81.0, 2.0, 0.0), (14.2, 78.0, 2.4, -2.0), (16.8, 79.0, 1.8, 0.0),
        (18.8, 83.0, 2.6, -2.0), (21.8, 79.0, 1.8, 0.0),
        (25.2, 76.0, 2.2, 0.0), (27.6, 74.0, 2.2, 2.0), (30.0, 79.0, 2.8, -2.0),
    ];
    for (t, m, d, sl) in dizi {
        place_flute(&mut buf, &mut rng, t, m, d, true, sl, 0.24, 0.10);
    }

    apply_stereo_reverb(&mut buf, 0.46, 0.86, 0.28);
    finalize_loop_pcm(buf, loop_secs, 0.160)
}

/// *Crossing Blades Beneath Thunder* (`combat`, 24s, E Yu driving martial groove).
#[allow(dead_code)]
fn compose_combat() -> Vec<u8> {
    let loop_secs = 24.0;
    let mut buf = StereoBuf::new(((loop_secs + TAIL_SECS) * MUSIC_SAMPLE_RATE as f32) as usize);
    let mut rng = LcgRng::new(7007);

    let e_scale = [52.0, 55.0, 57.0, 59.0, 62.0, 64.0, 67.0, 69.0, 71.0, 74.0, 76.0];
    let bar_len = 2.0_f32; // 120 BPM crisp 4/4 x 12 bars = 24s
    let roots = [40.0, 40.0, 43.0, 45.0, 40.0, 47.0, 45.0, 43.0, 40.0, 43.0, 45.0, 47.0];

    for (bar, &root) in roots.iter().enumerate() {
        let bt = bar as f32 * bar_len;
        // Driving Bo-gu war drum pulse.
        for (off, hz, g) in [(0.0, 88.0, 0.48), (0.75, 76.0, 0.30), (1.0, 84.0, 0.42), (1.5, 92.0, 0.36)] {
            let d = synth_bogu(hz, 0.36, &mut rng);
            buf.mix_mono_panned(bt + off, &d, g, -0.06);
        }
        // Crisp Muyu martial subdivisions.
        for off in [0.5_f32, 1.25, 1.75] {
            let my = synth_muyu(note_hz(83.0), 0.09);
            buf.mix_mono_panned(bt + off, &my, 0.14, 0.44);
        }
        // Galloping Guzheng battle ostinato.
        for k in 0..8 {
            let off = match k % 4 {
                0 => 0.0,
                1 => 7.0,
                2 => 12.0,
                _ => 7.0,
            };
            let pan = if k % 2 == 0 { -0.35 } else { 0.35 };
            place_guzheng(&mut buf, &mut rng, bt + k as f32 * 0.25, root + off, 0.65, 0.65, 0.22, pan);
        }
    }

    // Heroic urgent Dizi theme.
    let dizi = [
        (0.5, 64.0, 0.75, -2.0), (1.25, 67.0, 0.5, 0.0), (1.75, 71.0, 1.0, -2.0),
        (3.0, 69.0, 0.75, 0.0), (3.75, 67.0, 0.5, 0.0), (4.25, 64.0, 1.1, 2.0),
        (6.0, 71.0, 0.75, -2.0), (6.75, 74.0, 0.6, 0.0), (7.5, 76.0, 1.2, -2.0),
        (9.0, 74.0, 0.75, 0.0), (9.75, 71.0, 0.75, 0.0), (10.75, 69.0, 1.0, 2.0),
        // High martial chorus
        (12.25, 76.0, 0.85, -2.0), (13.25, 79.0, 0.75, 0.0), (14.25, 81.0, 1.1, -2.0),
        (15.5, 79.0, 0.75, 0.0), (16.5, 76.0, 0.85, 0.0), (17.5, 74.0, 0.9, 0.0),
        (18.75, 71.0, 0.9, 0.0), (19.75, 74.0, 0.85, -2.0), (20.75, 76.0, 1.2, -2.0),
        (22.25, 71.0, 1.3, 2.0),
    ];
    for (t, m, d, sl) in dizi {
        place_flute(&mut buf, &mut rng, t, m, d, true, sl, 0.28, 0.14);
    }

    // Dramatic sweeping battle guazou flourishes.
    add_guzheng_guazou(&mut buf, 5.4, &e_scale, true, 0.52, 0.17, -0.60, 0.60, &mut rng);
    add_guzheng_guazou(&mut buf, 11.4, &e_scale, true, 0.52, 0.18, 0.60, -0.60, &mut rng);
    add_guzheng_guazou(&mut buf, 23.2, &e_scale, false, 0.65, 0.16, 0.62, -0.62, &mut rng);

    apply_stereo_reverb(&mut buf, 0.28, 0.72, 0.35);
    finalize_loop_pcm(buf, loop_secs, 0.185)
}

/// Render a complete seamlessly looping 32 kHz stereo 16-bit PCM track for `mood`.
/// Promoted V2 Chinese Orchestra tracks power the live game soundtrack; `dungeon` keeps the
/// brooding subterranean vault theme.
pub fn render_music_track_pcm(mood: &str) -> Vec<u8> {
    match mood {
        "title" => crate::music_v2::render_v2_sample_pcm("v2_title_jade_peak"),
        "peaceful" => crate::music_v2::render_v2_sample_pcm("v2_canal_town"),
        "inn" => crate::music_v2::render_v2_sample_pcm("v2_rainy_inn"),
        "wilderness" => crate::music_v2::render_v2_sample_pcm("v2_mountain_wandering"),
        "sect" => crate::music_v2::render_v2_sample_pcm("v2_sect_daoist"),
        "dungeon" => compose_dungeon(),
        "celestial" => crate::music_v2::render_v2_sample_pcm("v2_celestial_palace"),
        "combat" => crate::music_v2::render_v2_sample_pcm("v2_combat_pipa_duel"),
        "boss" => crate::music_v2::render_v2_sample_pcm("v2_boss_tribulation"),
        _ => crate::music_v2::render_v2_sample_pcm("v2_mountain_wandering"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn all_nine_xianxia_music_tracks_pass_dsp_quality_gates() {
        for (mood, expected_secs) in [
            ("title", 32.0),
            ("peaceful", 28.0),
            ("inn", 28.0),
            ("wilderness", 32.0),
            ("sect", 32.0),
            ("dungeon", 32.0),
            ("celestial", 32.0),
            ("combat", 24.0),
            ("boss", 24.0),
        ] {
            let t0 = Instant::now();
            let pcm = render_music_track_pcm(mood);
            let ms = t0.elapsed().as_millis();
            assert_eq!(pcm.len() % 4, 0, "{mood}: stereo 16-bit PCM len must be multiple of 4");
            let frames = pcm.len() / 4;
            let expected_frames = (expected_secs * MUSIC_SAMPLE_RATE as f32) as usize;
            assert_eq!(frames, expected_frames, "{mood}: unexpected frame count");

            let mut peak = 0.0_f32;
            let mut sum_sq = 0.0_f64;
            let mut diff_sq = 0.0_f64;
            let mut first_l = 0.0_f32;
            let mut first_r = 0.0_f32;
            let mut last_l = 0.0_f32;
            let mut last_r = 0.0_f32;
            for i in 0..frames {
                let sl = i16::from_le_bytes([pcm[i * 4], pcm[i * 4 + 1]]) as f32 / 32767.0;
                let sr = i16::from_le_bytes([pcm[i * 4 + 2], pcm[i * 4 + 3]]) as f32 / 32767.0;
                assert!(sl.is_finite() && sr.is_finite(), "{mood}: non-finite sample");
                peak = peak.max(sl.abs()).max(sr.abs());
                sum_sq += (sl as f64) * (sl as f64) + (sr as f64) * (sr as f64);
                let d = (sl - sr) as f64;
                diff_sq += d * d;
                if i == 0 {
                    first_l = sl;
                    first_r = sr;
                }
                if i + 1 == frames {
                    last_l = sl;
                    last_r = sr;
                }
            }
            let rms = (sum_sq / (frames * 2) as f64).sqrt();
            let stereo_diff = (diff_sq / frames as f64).sqrt();
            let seam_jump = (last_l - first_l).abs().max((last_r - first_r).abs());
            println!(
                "[MusicSynth] mood={mood:<10} dur={expected_secs:.0}s render={ms:>3}ms peak={peak:.3} rms={rms:.3} stereo_diff={stereo_diff:.3} seam_jump={seam_jump:.4}"
            );
            assert!((0.35..=0.96).contains(&peak), "{mood}: peak {peak:.3} out of range");
            assert!((0.06..=0.28).contains(&rms), "{mood}: rms {rms:.3} out of range");
            assert!(stereo_diff > 0.012, "{mood}: stereo_diff {stereo_diff:.3} too narrow");
            assert!(seam_jump < 0.05, "{mood}: loop seam jump {seam_jump:.4} too large");
        }
    }
}
