//! V2 32 kHz Stereo Chinese Wuxia/Xianxia Physical-Modeling Orchestra (Audition Pack).
//!
//! Adds expressive continuous-phrase *Erhu* (python-skin formants + portamento + delayed
//! *rouxian* vibrato), *Pipa* (*jia* pluck + *lunzhi* 15 Hz tremolo rolls + chord strums),
//! connected-breath *Xiao*/*Dizi* (dynamic harmonic bloom + *dimo* membrane buzz + *huayin*
//! flicks), lush 5-voice bowed orchestral strings, enhanced *Guqin*/*Guzheng*, Chinese
//! percussion (*Taigu*, *Luo*, *Bo*, *Bangzi*, *Bianzhong*, jade chimes), and a silky
//! 8-comb stereo mountain-hall reverb with 32 ms pre-delay and seamless tail-folding.
//!
//! Pure deterministic Rust `f32` DSP with zero external crates and zero imports from `sim_core`.

#![allow(dead_code)]

use std::f32::consts::{PI, TAU};

pub const V2_SAMPLE_RATE: u32 = 32_000;
const TAIL_SECS: f32 = 5.5;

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

#[inline]
fn note_hz(midi: f32) -> f32 {
    440.0 * 2.0_f32.powf((midi - 69.0) / 12.0)
}

#[inline]
fn soft_clip(x: f32) -> f32 {
    x.tanh()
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

    fn mix_mono_panned(&mut self, start_sec: f32, samples: &[f32], gain: f32, pan: f32) {
        let start = (start_sec.max(0.0) * V2_SAMPLE_RATE as f32) as usize;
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

    fn mix_stereo(&mut self, start_sec: f32, sl: &[f32], sr: &[f32], gain: f32) {
        let start = (start_sec.max(0.0) * V2_SAMPLE_RATE as f32) as usize;
        if start >= self.l.len() {
            return;
        }
        let end = self.l.len().min(start + sl.len().min(sr.len()));
        for i in 0..(end - start) {
            self.l[start + i] += sl[i] * gain;
            self.r[start + i] += sr[i] * gain;
        }
    }
}

#[derive(Clone, Copy, Default)]
struct OnePoleLp(f32);

impl OnePoleLp {
    #[inline]
    fn tick(&mut self, x: f32, alpha: f32) -> f32 {
        self.0 += (x - self.0) * alpha;
        self.0
    }
}

/// Second-order biquad filter (bandpass, peaking EQ, or high-shelf).
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    fn bandpass(center_hz: f32, q: f32) -> Self {
        let sr = V2_SAMPLE_RATE as f32;
        let w0 = TAU * center_hz.clamp(40.0, sr * 0.44) / sr;
        let alpha = w0.sin() / (2.0 * q.max(0.25));
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b1: 0.0,
            b2: -alpha / a0,
            a1: (-2.0 * w0.cos()) / a0,
            a2: (1.0 - alpha) / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn peaking(freq_hz: f32, q: f32, gain_db: f32) -> Self {
        let sr = V2_SAMPLE_RATE as f32;
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = TAU * freq_hz.clamp(30.0, sr * 0.44) / sr;
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.25));
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: (-2.0 * cos_w) / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha / a) / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn high_shelf(freq_hz: f32, gain_db: f32) -> Self {
        let sr = V2_SAMPLE_RATE as f32;
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = TAU * freq_hz.clamp(200.0, sr * 0.44) / sr;
        let cos_w = w0.cos();
        let alpha = w0.sin() * 0.5 * ((a + 1.0 / a) * (1.0 / 0.7 - 1.0) + 2.0).max(0.01).sqrt();
        let sq = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * cos_w + sq;
        Self {
            b0: (a * ((a + 1.0) + (a - 1.0) * cos_w + sq)) / a0,
            b1: (-2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w)) / a0,
            b2: (a * ((a + 1.0) + (a - 1.0) * cos_w - sq)) / a0,
            a1: (2.0 * ((a - 1.0) - (a + 1.0) * cos_w)) / a0,
            a2: ((a + 1.0) - (a - 1.0) * cos_w - sq) / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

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

/// PolyBLEP-softened bandlimited sawtooth oscillator for bowed string cores.
#[inline]
fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

#[inline]
fn bandlimited_saw(phase_01: f32, dt: f32) -> f32 {
    (2.0 * phase_01 - 1.0) - poly_blep(phase_01, dt)
}

// ---------------------------------------------------------------------------
// 1. V2 Expressive Chinese Instruments
// ---------------------------------------------------------------------------

/// Connected phrase note: `(start_sec, midi, dur_sec, slide_semis, vib_cents, peak_gain)`.
type PhraseNote = (f32, f32, f32, f32, f32, f32);

/// *Erhu* (二胡) continuous legato bowed spike-fiddle phrase renderer.
/// Uses smooth portamento pitch glides, bow-pressure harmonic shaping, 3 python-skin
/// hexagonal resonator formants (760 / 1780 / 3150 Hz), rosin friction noise, and
/// delayed organic *rouxian* vibrato.
fn mix_erhu_phrase(buf: &mut StereoBuf, notes: &[PhraseNote], pan: f32, gain: f32, rng: &mut LcgRng) {
    if notes.is_empty() {
        return;
    }
    let sr = V2_SAMPLE_RATE as f32;
    let first_t = notes[0].0;
    let last_end = notes.iter().map(|n| n.0 + n.2).fold(first_t, f32::max) + 0.35;
    let total_n = ((last_end - first_t).max(0.2) * sr) as usize;
    let mut out = vec![0.0_f32; total_n];

    let mut res_chest = Biquad::bandpass(760.0, 2.4);
    let mut res_vocal = Biquad::bandpass(1780.0, 3.2);
    let mut res_silk = Biquad::bandpass(3150.0, 2.8);
    let mut res_rosin = Biquad::bandpass(4200.0, 2.0);
    let mut warmth_lp = OnePoleLp::default();
    let mut body_shelf = Biquad::peaking(260.0, 0.9, 3.2);

    let mut phase = 0.0_f32;
    let mut cur_midi = notes[0].1;
    let mut cur_amp = 0.0_f32;
    let mut bow_press_smooth = 0.0_f32;

    for (i, sample) in out.iter_mut().enumerate() {
        let t = first_t + i as f32 / sr;
        let mut active: Option<(usize, &PhraseNote)> = None;
        for (idx, nt) in notes.iter().enumerate() {
            if t >= nt.0 && t < nt.0 + nt.2 {
                active = Some((idx, nt));
                break;
            }
        }
        let (target_midi, target_amp, vib_cents, note_age, legato_prev) = if let Some((idx, &(ns, m, nd, sl, vc, pg))) = active {
            let age = t - ns;
            let rem = (ns + nd) - t;
            let prev_connected = idx > 0 && (ns - (notes[idx - 1].0 + notes[idx - 1].2)).abs() < 0.06;
            let next_connected = idx + 1 < notes.len() && (notes[idx + 1].0 - (ns + nd)).abs() < 0.06;
            let atk_t = if prev_connected { 0.032 } else { 0.095 };
            let rel_t = if next_connected { 0.038 } else { (nd * 0.28).clamp(0.10, 0.36) };
            let a_env = (age / atk_t).min(1.0).powf(0.8);
            let r_env = (rem / rel_t).clamp(0.0, 1.0).powf(1.2);
            let arch = 0.80 + 0.26 * (PI * (age / nd.max(0.05))).sin();
            let slide_off = if !prev_connected && age < 0.11 && sl.abs() > 0.01 {
                let u = age / 0.11;
                sl * (1.0 - (1.0 - u) * (1.0 - u))
            } else {
                0.0
            };
            (m + slide_off, pg * a_env * r_env * arch, vc, age, prev_connected)
        } else {
            (cur_midi, 0.0, 0.0, 0.0, false)
        };

        // Smooth portamento glide between legato notes.
        let glide_rate = if legato_prev && note_age < 0.085 { 0.0022 } else { 0.018 };
        cur_midi += (target_midi - cur_midi) * glide_rate;
        cur_amp += (target_amp - cur_amp) * 0.0065;
        bow_press_smooth += (target_amp - bow_press_smooth) * 0.002;

        // Delayed rouxian vibrato (slightly slower and deeper on sustained singing tones).
        let vib = if note_age > 0.16 && cur_amp > 0.02 {
            let ve = ((note_age - 0.16) / 0.24).min(1.0);
            let drift = (TAU * 0.41 * t).sin() * 0.15;
            (TAU * (5.25 + drift) * (note_age - 0.16)).sin() * vib_cents * ve
        } else {
            0.0
        };
        let f_inst = note_hz(cur_midi + vib / 100.0).clamp(180.0, 2600.0);
        let dt = f_inst / sr;
        phase = (phase + dt).fract();

        // Bowed-string core with asymmetric python-skin saturation driven by bow pressure.
        let saw = bandlimited_saw(phase, dt);
        let sub_sin = (phase * TAU).sin();
        let raw_core = saw * (0.58 + 0.30 * bow_press_smooth) + sub_sin * 0.42;
        let skin = raw_core + 0.14 * raw_core * raw_core * bow_press_smooth;
        let rosin = res_rosin.tick(rng.next_bipolar()) * (0.045 + 0.06 * bow_press_smooth);

        let exc = skin + rosin;
        let f1 = res_chest.tick(exc) * 0.72;
        let f2 = res_vocal.tick(exc) * 0.62;
        let f3 = res_silk.tick(exc) * 0.32;
        let direct = warmth_lp.tick(exc, 0.22 + 0.18 * bow_press_smooth) * 0.34;
        let tone = body_shelf.tick(direct + f1 + f2 + f3);
        let amp_vib = 1.0 + if note_age > 0.16 { (TAU * 5.25 * (note_age - 0.16)).sin() * 0.04 } else { 0.0 };
        *sample = soft_clip(tone * 0.92) * cur_amp * amp_vib;
    }

    buf.mix_mono_panned(first_t, &out, gain, pan);
}

/// *Pipa* (琵琶) crisp pear-bodied plucked martial lute.
fn synth_pipa(freq: f32, dur: f32, bright: f32, rng: &mut LcgRng) -> Vec<f32> {
    let sr = V2_SAMPLE_RATE as f32;
    let n = (dur.max(0.06) * sr) as usize;
    let mut out = vec![0.0_f32; n];
    let f = freq.max(120.0);
    let period = (sr / f).max(6.0);
    let mut dl = FracDelay::new(period.ceil() as usize + 8);
    let mut lp_loop = OnePoleLp::default();
    let mut res_pear1 = Biquad::bandpass(340.0, 2.5);
    let mut res_pear2 = Biquad::bandpass(1120.0, 2.8);

    let exc_len = period.round() as usize;
    let mut exc = vec![0.0_f32; exc_len];
    for (i, e) in exc.iter_mut().enumerate() {
        let u = i as f32 / exc_len as f32;
        // Sharp fingernail jia snap near bridge.
        let snap = if u < 0.22 { 1.0 - u / 0.22 } else { -(u - 0.22) * 0.25 };
        *e = snap * 0.72 + rng.next_bipolar() * (0.48 + bright * 0.25);
    }

    let decay = if f < 320.0 { 0.9962 } else { 0.9948 };
    let damp = (0.64 + bright * 0.24).clamp(0.45, 0.88);
    let tail_len = (0.04 * sr) as usize;

    for (i, sample) in out.iter_mut().enumerate() {
        let delayed = dl.read_frac(period - 0.5);
        let fb = lp_loop.tick(delayed, damp) * decay;
        let ex_s = if i < exc_len { exc[i] * 0.78 } else { 0.0 };
        dl.push(fb + ex_s);
        let body = res_pear1.tick(delayed) * 0.42 + res_pear2.tick(delayed) * 0.34;
        let tail = ((n - i) as f32 / tail_len.max(1) as f32).min(1.0);
        *sample = soft_clip((delayed * 0.74 + body) * 1.15) * tail * 0.72;
    }
    out
}

/// Rapid 5-finger *Pipa* *lunzhi* (轮指) tremolo roll with expressive swell.
fn add_pipa_lunzhi(
    buf: &mut StereoBuf,
    start_sec: f32,
    midi: f32,
    dur_sec: f32,
    gain: f32,
    pan: f32,
    rng: &mut LcgRng,
) {
    let rate_hz = 15.0_f32;
    let step = 1.0 / rate_hz;
    let count = ((dur_sec * rate_hz).round() as usize).max(3);
    for i in 0..count {
        let u = i as f32 / count.max(1) as f32;
        let swell = 0.62 + 0.48 * (PI * u).sin();
        let accent = if i % 5 == 0 { 1.14 } else { 0.88 + rng.next_unit() * 0.14 };
        let jitter = (rng.next_unit() - 0.5) * 0.004;
        let s = synth_pipa(note_hz(midi), 0.32, 0.52 + u * 0.18, rng);
        buf.mix_mono_panned((start_sec + i as f32 * step + jitter).max(0.0), &s, gain * swell * accent, pan);
    }
}

/// Dramatic 4-string martial *Pipa* chord strum (*sao*).
fn add_pipa_sao(
    buf: &mut StereoBuf,
    start_sec: f32,
    midis: &[f32],
    gain: f32,
    pan: f32,
    rng: &mut LcgRng,
) {
    for (i, &m) in midis.iter().enumerate() {
        let t = start_sec + i as f32 * 0.011;
        let s = synth_pipa(note_hz(m), 0.95, 0.72, rng);
        buf.mix_mono_panned(t, &s, gain * (0.95 - i as f32 * 0.06), pan + (i as f32 - 1.5) * 0.06);
    }
}

/// Connected-breath *Xiao* or *Dizi* phrase with *huayin* flicks, dynamic harmonic bloom,
/// and *dimo* reed membrane shimmer on *Dizi*.
fn mix_flute_phrase(
    buf: &mut StereoBuf,
    notes: &[PhraseNote],
    is_dizi: bool,
    pan: f32,
    gain: f32,
    rng: &mut LcgRng,
) {
    if notes.is_empty() {
        return;
    }
    let sr = V2_SAMPLE_RATE as f32;
    let first_t = notes[0].0;
    let last_end = notes.iter().map(|n| n.0 + n.2).fold(first_t, f32::max) + 0.35;
    let total_n = ((last_end - first_t).max(0.2) * sr) as usize;
    let mut out = vec![0.0_f32; total_n];

    let mid_f = note_hz(notes[0].1);
    let mut bp_breath = Biquad::bandpass(mid_f * if is_dizi { 2.2 } else { 1.7 }, 2.4);
    let mut bp_dimo = Biquad::bandpass(2150.0, 2.2);
    let mut lp_tone = OnePoleLp::default();
    let mut phase = 0.0_f32;
    let mut cur_midi = notes[0].1;
    let mut cur_amp = 0.0_f32;

    for (i, sample) in out.iter_mut().enumerate() {
        let t = first_t + i as f32 / sr;
        let mut active: Option<(usize, &PhraseNote)> = None;
        for (idx, nt) in notes.iter().enumerate() {
            if t >= nt.0 && t < nt.0 + nt.2 {
                active = Some((idx, nt));
                break;
            }
        }
        let (target_midi, target_amp, vib_cents, age, prev_conn, chiff_env) =
            if let Some((idx, &(ns, m, nd, sl, vc, pg))) = active {
                let age = t - ns;
                let rem = (ns + nd) - t;
                let prev_c = idx > 0 && (ns - (notes[idx - 1].0 + notes[idx - 1].2)).abs() < 0.06;
                let next_c = idx + 1 < notes.len() && (notes[idx + 1].0 - (ns + nd)).abs() < 0.06;
                let atk_t = if prev_c { 0.025 } else if is_dizi { 0.055 } else { 0.11 };
                let rel_t = if next_c { 0.03 } else { (nd * 0.25).clamp(0.10, 0.34) };
                let a = (age / atk_t).min(1.0).powf(0.82);
                let r = (rem / rel_t).clamp(0.0, 1.0).powf(1.2);
                let arch = 0.84 + 0.22 * (PI * (age / nd.max(0.05))).sin();
                // Fast huayin grace flick on start of Dizi notes when slide requested.
                let slide_off = if age < 0.075 && sl.abs() > 0.01 {
                    let u = age / 0.075;
                    sl * (1.0 - (1.0 - u) * (1.0 - u))
                } else {
                    0.0
                };
                let ch = if prev_c { 0.25 } else { (1.0 - age / 0.09).clamp(0.0, 1.0) };
                (m + slide_off, pg * a * r * arch, vc, age, prev_c, ch)
            } else {
                (cur_midi, 0.0, 0.0, 0.0, false, 0.0)
            };

        let glide = if prev_conn && age < 0.06 { 0.004 } else { 0.022 };
        cur_midi += (target_midi - cur_midi) * glide;
        cur_amp += (target_amp - cur_amp) * 0.008;

        let vib = if age > 0.20 && cur_amp > 0.02 {
            let ve = ((age - 0.20) / 0.22).min(1.0);
            (TAU * (if is_dizi { 5.4 } else { 4.6 }) * (age - 0.20)).sin() * vib_cents * ve
        } else {
            0.0
        };
        let f_inst = note_hz(cur_midi + vib / 100.0).clamp(180.0, 3200.0);
        phase += TAU * f_inst / sr;

        // Dynamic harmonic bloom driven by breath intensity.
        let bloom = cur_amp.clamp(0.0, 1.0);
        let h1 = phase.sin();
        let h2 = (phase * 2.0).sin() * (if is_dizi { 0.22 + 0.24 * bloom } else { 0.14 + 0.14 * bloom });
        let h3 = (phase * 3.0).sin() * (if is_dizi { 0.08 + 0.16 * bloom } else { 0.03 + 0.06 * bloom });
        let mut tone = h1 + h2 + h3;

        // Threshold-driven dimo reed membrane buzz on Dizi.
        if is_dizi && bloom > 0.22 {
            let over = (bloom - 0.22) * 1.4;
            let buz = (tone * 1.6).tanh();
            let dimo = bp_dimo.tick(buz * buz * buz + rng.next_bipolar() * 0.08);
            tone += dimo * over * 0.42;
        }

        let breath_nz = bp_breath.tick(rng.next_bipolar());
        let nz_g = (if is_dizi { 0.055 } else { 0.095 }) + chiff_env * 0.20;
        let raw = tone * 0.56 * cur_amp + breath_nz * nz_g * cur_amp;
        *sample = lp_tone.tick(raw, if is_dizi { 0.48 } else { 0.28 });
    }

    buf.mix_mono_panned(first_t, &out, gain, pan);
}

/// Lush 5-voice bowed orchestral string ensemble (stereo L/R).
fn add_orchestral_strings(buf: &mut StereoBuf, start_sec: f32, midi: f32, dur: f32, gain: f32) {
    let sr = V2_SAMPLE_RATE as f32;
    let n = (dur.max(0.5) * sr) as usize;
    let mut sl = vec![0.0_f32; n];
    let mut sr_buf = vec![0.0_f32; n];

    let detunes = [-9.5_f32, -4.0, 0.0, 4.2, 10.0];
    let pans = [-0.72_f32, -0.34, 0.0, 0.36, 0.72];
    let mut phases = [0.0_f32; 5];
    let base_f = note_hz(midi);
    let fade_in = (dur * 0.28).clamp(0.45, 1.8);
    let fade_out = (dur * 0.32).clamp(0.55, 2.0);
    let mut lp_l1 = OnePoleLp::default();
    let mut lp_r1 = OnePoleLp::default();
    let mut chest_l = Biquad::peaking(260.0, 0.9, 2.5);
    let mut chest_r = Biquad::peaking(260.0, 0.9, 2.5);

    for i in 0..n {
        let t = i as f32 / sr;
        let atk = (t / fade_in).min(1.0);
        let rel = ((dur - t) / fade_out).clamp(0.0, 1.0);
        let env = (atk * PI * 0.5).sin() * (rel * PI * 0.5).sin();
        let mut al = 0.0_f32;
        let mut ar = 0.0_f32;
        for v in 0..5 {
            let vib = (TAU * (4.1 + v as f32 * 0.23) * t + v as f32).sin() * 4.5;
            let f = base_f * 2.0_f32.powf((detunes[v] + vib) / 1200.0);
            let dt = f / sr;
            phases[v] = (phases[v] + dt).fract();
            let bow_swell = 0.90 + 0.12 * (TAU * (0.28 + v as f32 * 0.07) * t + v as f32 * 1.1).sin();
            let sig = (bandlimited_saw(phases[v], dt) * 0.52 + (phases[v] * TAU).sin() * 0.48) * bow_swell;
            let ang = (pans[v] * 0.5 + 0.5) * (PI * 0.5);
            al += sig * ang.cos();
            ar += sig * ang.sin();
        }
        sl[i] = chest_l.tick(lp_l1.tick(al * 0.22 * env, 0.15));
        sr_buf[i] = chest_r.tick(lp_r1.tick(ar * 0.22 * env, 0.15));
    }

    buf.mix_stereo(start_sec, &sl, &sr_buf, gain);
}

#[allow(clippy::enum_variant_names)]
#[derive(Clone, Copy)]
enum GuqinStyle {
    SanYin,
    AnYin,
    FanYin,
}

fn synth_guqin_v2(
    freq: f32,
    dur: f32,
    style: GuqinStyle,
    slide_semis: f32,
    rng: &mut LcgRng,
) -> Vec<f32> {
    let sr = V2_SAMPLE_RATE as f32;
    let n = (dur.max(0.1) * sr) as usize;
    let mut out = vec![0.0_f32; n];

    if matches!(style, GuqinStyle::FanYin) {
        let f_harm = freq * 2.0;
        let atk = (0.007 * sr) as usize;
        for (i, sample) in out.iter_mut().enumerate() {
            let t = i as f32 / sr;
            let env = (i as f32 / atk.max(1) as f32).min(1.0) * (-t * 1.38).exp();
            let s1 = (TAU * f_harm * t).sin() * 0.72;
            let s2 = (TAU * f_harm * 1.999 * t).sin() * 0.18 * (-t * 2.1).exp();
            let s3 = (TAU * f_harm * 3.001 * t).sin() * 0.065 * (-t * 3.5).exp();
            let touch = if i < (0.015 * sr) as usize {
                rng.next_bipolar() * (1.0 - i as f32 / (0.015 * sr)) * 0.04
            } else {
                0.0
            };
            let tail = ((n - i) as f32 / (0.10 * sr)).min(1.0);
            *sample = (s1 + s2 + s3 + touch) * env * tail * 0.68;
        }
        return out;
    }

    let base_freq = freq.max(55.0);
    let mut dl = FracDelay::new(((sr / (base_freq * 0.68)).ceil() as usize) + 8);
    let mut lp_loop = OnePoleLp::default();
    let mut lp_body = OnePoleLp::default();
    let mut body1 = Biquad::bandpass(190.0, 2.2);
    let mut body2 = Biquad::bandpass(430.0, 2.4);

    let exc_len = (sr / base_freq).round().max(8.0) as usize;
    let mut exc_lp = OnePoleLp::default();
    let mut exc = vec![0.0_f32; exc_len];
    for (i, e) in exc.iter_mut().enumerate() {
        let u = i as f32 / exc_len as f32;
        let cos_bump = (1.0 - (TAU * u).cos()) * 0.5 - 0.30;
        *e = cos_bump * 0.85 + exc_lp.tick(rng.next_bipolar(), 0.30) * 0.18;
    }

    let decay = match style {
        GuqinStyle::SanYin => 0.9982,
        GuqinStyle::AnYin => 0.9974,
        GuqinStyle::FanYin => 0.997,
    };
    let damp = match style {
        GuqinStyle::SanYin => 0.42,
        GuqinStyle::AnYin => 0.48,
        GuqinStyle::FanYin => 0.5,
    };
    let atk_len = (0.005 * sr) as usize;
    let tail_len = (0.14 * sr) as usize;

    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / sr;
        let mut f_inst = base_freq;
        if matches!(style, GuqinStyle::AnYin) {
            if t < 0.14 && slide_semis.abs() > 0.01 {
                let u = t / 0.14;
                f_inst *= 2.0_f32.powf(slide_semis * (1.0 - (1.0 - u) * (1.0 - u)) / 12.0);
            }
            if t > 0.22 {
                let ve = ((t - 0.22) / 0.25).min(1.0);
                f_inst *= 2.0_f32.powf((TAU * 4.4 * (t - 0.22)).sin() * 7.5 * ve / 1200.0);
            }
        }
        let d_len = (sr / f_inst).max(4.0) - 0.5;
        let delayed = dl.read_frac(d_len);
        dl.push(lp_loop.tick(delayed, damp) * decay + if i < exc_len { exc[i] * 0.74 } else { 0.0 });
        let scrape = if matches!(style, GuqinStyle::AnYin) && t < 0.14 && slide_semis.abs() > 0.01 {
            rng.next_bipolar() * (1.0 - t / 0.14) * 0.020
        } else {
            0.0
        };
        let raw = delayed + scrape;
        let body = body1.tick(raw) * 0.30 + body2.tick(raw) * 0.18;
        let warm = lp_body.tick(raw * 0.78 + body, 0.38);
        let atk = (i as f32 / atk_len.max(1) as f32).min(1.0);
        let tail = ((n - i) as f32 / tail_len.max(1) as f32).min(1.0);
        *sample = warm * atk * tail * 0.92;
    }
    out
}

fn synth_guzheng_v2(freq: f32, dur: f32, bright: f32, rng: &mut LcgRng) -> Vec<f32> {
    let sr = V2_SAMPLE_RATE as f32;
    let n = (dur.max(0.08) * sr) as usize;
    let mut out = vec![0.0_f32; n];
    let f = freq.max(82.0);
    let period = (sr / f).max(6.0);
    let mut dl = FracDelay::new(period.ceil() as usize + 8);
    let mut lp_loop = OnePoleLp::default();
    let mut res1 = Biquad::bandpass(280.0, 2.0);
    let mut res2 = Biquad::bandpass(690.0, 2.3);
    let exc_len = period.round() as usize;
    let pick_shift = ((exc_len as f32 * 0.16).round() as usize).max(1);
    let mut raw_ex = vec![0.0_f32; exc_len];
    let mut ex_lp = OnePoleLp::default();
    for (i, e) in raw_ex.iter_mut().enumerate() {
        let u = i as f32 / exc_len as f32;
        let tri = 1.0 - 2.0 * (u - 0.5).abs();
        *e = tri * 0.56 + ex_lp.tick(rng.next_bipolar(), 0.45 + bright * 0.30) * (0.44 + bright * 0.20);
    }
    let decay = if f < 300.0 { 0.9976 } else { 0.9966 };
    let damp = (0.56 + bright * 0.26).clamp(0.42, 0.86);
    let tail_len = (0.09 * sr) as usize;
    for (i, sample) in out.iter_mut().enumerate() {
        let delayed = dl.read_frac(period - 0.5);
        let ex_s = if i < exc_len {
            let shifted = if i >= pick_shift { raw_ex[i - pick_shift] } else { 0.0 };
            (raw_ex[i] - 0.62 * shifted) * 0.72
        } else {
            0.0
        };
        dl.push(lp_loop.tick(delayed, damp) * decay + ex_s);
        let t = i as f32 / sr;
        let body = res1.tick(delayed) * 0.24 + res2.tick(delayed) * 0.18;
        let shimmer = (TAU * f * 2.0 * t).sin() * 0.045 * (-t * 4.4).exp();
        let tail = ((n - i) as f32 / tail_len.max(1) as f32).min(1.0);
        *sample = (delayed * 0.82 + body + shimmer) * tail * 0.78;
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn add_guzheng_guazou_v2(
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
    for i in 0..count {
        let idx = if ascending { i } else { count - 1 - i };
        let u = i as f32 / (count.max(2) - 1) as f32;
        // Gentle musical acceleration curve on waterfall sweep.
        let shaped_u = u * u * 0.35 + u * 0.65;
        let pan = pan_start + (pan_end - pan_start) * u;
        let s = synth_guzheng_v2(note_hz(scale_midis[idx]), 1.5 + u * 0.6, 0.38 + u * 0.25, rng);
        let g = gain * (0.68 + 0.34 * (u * PI).sin().max(0.25));
        let jitter = (rng.next_unit() - 0.5) * 0.005;
        buf.mix_mono_panned((start_sec + shaped_u * span_sec + jitter).max(0.0), &s, g, pan);
    }
}

// Percussion suite
fn synth_taigu(base_hz: f32, dur: f32, rng: &mut LcgRng) -> Vec<f32> {
    let sr = V2_SAMPLE_RATE as f32;
    let n = (dur.max(0.18) * sr) as usize;
    let mut out = vec![0.0_f32; n];
    let mut phase = 0.0_f32;
    let mut lp = OnePoleLp::default();
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / sr;
        let f_inst = base_hz * (0.50 + 0.50 * (-t * 11.5).exp());
        phase += TAU * f_inst / sr;
        let sub = (phase.sin() + 0.24 * (phase * 1.58).sin()) * (-t * 4.2).exp() * 0.92;
        let skin = lp.tick(rng.next_bipolar(), 0.24) * (-t * 28.0).exp() * 0.42;
        let atk = (t / 0.003).min(1.0);
        *sample = soft_clip((sub + skin) * 1.25) * atk * 0.88;
    }
    out
}

fn synth_luo_gong(base_hz: f32, dur: f32, rng: &mut LcgRng) -> Vec<f32> {
    let sr = V2_SAMPLE_RATE as f32;
    let n = (dur.max(0.6) * sr) as usize;
    let mut out = vec![0.0_f32; n];
    let mut bp = Biquad::bandpass(base_hz * 4.5, 0.8);
    let ratios = [(1.0_f32, 0.50_f32, 0.65_f32), (1.37, 0.30, 0.92), (1.92, 0.24, 1.35), (2.74, 0.16, 1.95), (3.81, 0.10, 2.8)];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / sr;
        // Characteristic rising shimmer bloom of a bronze Luo gong.
        let bloom = (t / 0.12).min(1.0);
        let mut s = 0.0_f32;
        for &(r, a, d) in &ratios {
            let drift = 1.0 + 0.006 * (TAU * 0.9 * t).sin();
            s += (TAU * base_hz * r * drift * t).sin() * a * (-t * d).exp();
        }
        let wash = bp.tick(rng.next_bipolar()) * (-t * 1.2).exp() * bloom * 0.26;
        let tail = ((n - i) as f32 / (0.25 * sr)).min(1.0);
        *sample = soft_clip((s * bloom + wash) * 1.1) * tail * 0.78;
    }
    out
}

fn synth_bo_cymbal(dur: f32, rng: &mut LcgRng) -> Vec<f32> {
    let sr = V2_SAMPLE_RATE as f32;
    let n = (dur.max(0.25) * sr) as usize;
    let mut out = vec![0.0_f32; n];
    let mut bp1 = Biquad::bandpass(4200.0, 0.9);
    let mut bp2 = Biquad::bandpass(7800.0, 1.1);
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / sr;
        let nz = rng.next_bipolar();
        let metal = bp1.tick(nz) * 0.6 + bp2.tick(nz) * 0.55;
        let env = (t / 0.003).min(1.0) * (-t * 3.6).exp();
        *sample = metal * env * 0.55;
    }
    out
}

fn synth_bangzi(freq: f32, dur: f32) -> Vec<f32> {
    let sr = V2_SAMPLE_RATE as f32;
    let n = (dur.max(0.05) * sr) as usize;
    let mut out = vec![0.0_f32; n];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / sr;
        let s = (TAU * freq * t).sin() * 0.68 * (-t * 38.0).exp()
            + (TAU * freq * 1.72 * t).sin() * 0.32 * (-t * 54.0).exp();
        *sample = s * (t / 0.0015).min(1.0) * 0.62;
    }
    out
}

fn synth_bianzhong(freq: f32, dur: f32) -> Vec<f32> {
    let sr = V2_SAMPLE_RATE as f32;
    let n = (dur.max(0.5) * sr) as usize;
    let mut out = vec![0.0_f32; n];
    let atk = (0.004 * sr) as usize;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / sr;
        let ea = (i as f32 / atk.max(1) as f32).min(1.0);
        let s = (TAU * freq * t).sin() * 0.45 * (-t * 0.65).exp()
            + (TAU * freq * 1.0035 * t).sin() * 0.28 * (-t * 0.78).exp()
            + (TAU * freq * 2.0 * t).sin() * 0.18 * (-t * 1.35).exp()
            + (TAU * freq * 2.756 * t).sin() * 0.12 * (-t * 2.0).exp()
            + (TAU * freq * 4.07 * t).sin() * 0.06 * (-t * 3.1).exp();
        let tail = ((n - i) as f32 / (0.18 * sr)).min(1.0);
        *sample = s * ea * tail * 0.80;
    }
    out
}

fn synth_jade_chime(freq: f32, dur: f32) -> Vec<f32> {
    let sr = V2_SAMPLE_RATE as f32;
    let n = (dur.max(0.2) * sr) as usize;
    let mut out = vec![0.0_f32; n];
    let atk = (0.002 * sr) as usize;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / sr;
        let ea = (i as f32 / atk.max(1) as f32).min(1.0);
        let s = (TAU * freq * t).sin() * 0.54 * (-t * 1.9).exp()
            + (TAU * freq * 2.0025 * t).sin() * 0.24 * (-t * 3.2).exp()
            + (TAU * freq * 3.89 * t).sin() * 0.08 * (-t * 6.0).exp();
        let tail = ((n - i) as f32 / (0.08 * sr)).min(1.0);
        *sample = s * ea * tail * 0.58;
    }
    out
}

// ---------------------------------------------------------------------------
// 2. Silky 8-Comb Stereo Mountain-Hall Reverb & Warm Mastering
// ---------------------------------------------------------------------------

struct Comb {
    buf: Vec<f32>,
    idx: usize,
    lp: f32,
}

impl Comb {
    fn new(len: usize) -> Self {
        Self { buf: vec![0.0; len.max(8)], idx: 0, lp: 0.0 }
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
        Self { buf: vec![0.0; len.max(8)], idx: 0 }
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let b = self.buf[self.idx];
        let y = -x + b;
        self.buf[self.idx] = x + b * 0.5;
        self.idx = (self.idx + 1) % self.buf.len();
        y
    }
}

fn apply_mountain_hall_reverb(buf: &mut StereoBuf, wet: f32, decay: f32, damp: f32) {
    let n = buf.l.len();
    let pre_delay = (0.032 * V2_SAMPLE_RATE as f32) as usize; // 32 ms keeps solos crisp upfront
    let er_l = [(607usize, 0.22_f32), (1181, 0.14), (1999, 0.09)];
    let er_r = [(739usize, 0.22_f32), (1327, 0.14), (2143, 0.09)];

    let mut combs_l = [
        Comb::new(1487), Comb::new(1613), Comb::new(1789), Comb::new(1931),
        Comb::new(2087), Comb::new(2243), Comb::new(2417), Comb::new(2593),
    ];
    let mut combs_r = [
        Comb::new(1523), Comb::new(1657), Comb::new(1823), Comb::new(1973),
        Comb::new(2129), Comb::new(2287), Comb::new(2459), Comb::new(2633),
    ];
    let mut ap_l = [Allpass::new(347), Allpass::new(223), Allpass::new(149)];
    let mut ap_r = [Allpass::new(389), Allpass::new(241), Allpass::new(163)];

    let dry = (1.0 - wet * 0.36).clamp(0.50, 1.0);
    let mut rl = vec![0.0_f32; n];
    let mut rr = vec![0.0_f32; n];

    for i in 0..n {
        let src_i = i.saturating_sub(pre_delay);
        let in_l = if i >= pre_delay { buf.l[src_i] } else { 0.0 };
        let in_r = if i >= pre_delay { buf.r[src_i] } else { 0.0 };
        let mut el = 0.0;
        for &(d, g) in &er_l {
            if src_i >= d { el += buf.l[src_i - d] * g; }
        }
        let mut er = 0.0;
        for &(d, g) in &er_r {
            if src_i >= d { er += buf.r[src_i - d] * g; }
        }
        let xl = (in_l * 0.78 + in_r * 0.22) * 0.42;
        let xr = (in_r * 0.78 + in_l * 0.22) * 0.42;
        let mut sl = 0.0;
        let mut sr = 0.0;
        for c in &mut combs_l { sl += c.tick(xl, decay, damp); }
        for c in &mut combs_r { sr += c.tick(xr, decay, damp); }
        let mut wl = sl * 0.14 + el * 0.85;
        let mut wr = sr * 0.14 + er * 0.85;
        for a in &mut ap_l { wl = a.tick(wl); }
        for a in &mut ap_r { wr = a.tick(wr); }
        rl[i] = wl;
        rr[i] = wr;
    }

    for i in 0..n {
        buf.l[i] = buf.l[i] * dry + rl[i] * wet;
        buf.r[i] = buf.r[i] * dry + rr[i] * wet;
    }
}

fn finalize_v2_pcm(buf: StereoBuf, loop_secs: f32, target_rms: f32) -> Vec<u8> {
    let sr = V2_SAMPLE_RATE as usize;
    let loop_len = (loop_secs * sr as f32).round() as usize;
    let mut l = vec![0.0_f32; loop_len];
    let mut r = vec![0.0_f32; loop_len];

    let copy_n = loop_len.min(buf.l.len());
    l[..copy_n].copy_from_slice(&buf.l[..copy_n]);
    r[..copy_n].copy_from_slice(&buf.r[..copy_n]);
    if buf.l.len() > loop_len {
        let tail_len = (buf.l.len() - loop_len).min(loop_len);
        for i in 0..tail_len {
            l[i] += buf.l[loop_len + i];
            r[i] += buf.r[loop_len + i];
        }
    }

    // Gentle mud-cut EQ (-1.8 dB @ 340 Hz) + silk air-lift (+1.6 dB @ 4.8 kHz) + 28 Hz DC block.
    let mut mud_l = Biquad::peaking(340.0, 1.1, -1.8);
    let mut mud_r = Biquad::peaking(340.0, 1.1, -1.8);
    let mut air_l = Biquad::high_shelf(4800.0, 1.6);
    let mut air_r = Biquad::high_shelf(4800.0, 1.6);
    let r_dc = 1.0 - (TAU * 28.0 / sr as f32);
    let (mut xl1, mut yl1, mut xr1, mut yr1) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
    for i in 0..loop_len {
        let el = air_l.tick(mud_l.tick(l[i]));
        let yl = el - xl1 + r_dc * yl1;
        xl1 = el;
        yl1 = yl;
        l[i] = yl;

        let er = air_r.tick(mud_r.tick(r[i]));
        let yr = er - xr1 + r_dc * yr1;
        xr1 = er;
        yr1 = yr;
        r[i] = yr;
    }

    // Balanced RMS normalization + soft tanh ceiling (<= 0.90).
    let mut sum_sq = 0.0_f64;
    for i in 0..loop_len {
        sum_sq += (l[i] as f64) * (l[i] as f64) + (r[i] as f64) * (r[i] as f64);
    }
    let cur_rms = (sum_sq / (loop_len.max(1) * 2) as f64).sqrt() as f32;
    let gain = if cur_rms > 1e-4 { (target_rms / cur_rms).clamp(0.15, 7.0) } else { 1.0 };
    for i in 0..loop_len {
        l[i] = soft_clip(l[i] * gain * 1.04) * 0.90;
        r[i] = soft_clip(r[i] * gain * 1.04) * 0.90;
    }

    // Clickless 16 ms cosine wrap seam.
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

    let mut pcm = Vec::with_capacity(loop_len * 4);
    for i in 0..loop_len {
        pcm.extend_from_slice(&((l[i].clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        pcm.extend_from_slice(&((r[i].clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    pcm
}

// ---------------------------------------------------------------------------
// 3. Eight Distinct V2 Audition Tracks
// ---------------------------------------------------------------------------

fn qin(buf: &mut StereoBuf, rng: &mut LcgRng, t: f32, m: f32, d: f32, st: GuqinStyle, sl: f32, g: f32, p: f32) {
    let s = synth_guqin_v2(note_hz(m), d, st, sl, rng);
    buf.mix_mono_panned(t, &s, g, p);
}

fn zheng(buf: &mut StereoBuf, rng: &mut LcgRng, t: f32, m: f32, d: f32, br: f32, g: f32, p: f32) {
    let s = synth_guzheng_v2(note_hz(m), d, br, rng);
    buf.mix_mono_panned(t, &s, g, p);
}

/// 1. *Clouds Over Jade Peak V2* (`v2_title_jade_peak`, 32s, D Gong/Yu).
fn compose_v2_title_jade_peak() -> Vec<u8> {
    let loop_secs = 32.0;
    let mut buf = StereoBuf::new(((loop_secs + TAIL_SECS) * V2_SAMPLE_RATE as f32) as usize);
    let mut rng = LcgRng::new(8101);
    let d_scale = [50.0, 52.0, 55.0, 57.0, 59.0, 62.0, 64.0, 67.0, 69.0, 71.0, 74.0, 76.0];

    // Orchestral string choir harmonic arch.
    add_orchestral_strings(&mut buf, 0.0, 38.0, 10.5, 0.24);
    add_orchestral_strings(&mut buf, 9.2, 43.0, 9.2, 0.26);
    add_orchestral_strings(&mut buf, 16.5, 47.0, 8.2, 0.32);
    add_orchestral_strings(&mut buf, 16.5, 54.0, 8.2, 0.20);
    add_orchestral_strings(&mut buf, 23.2, 38.0, 9.5, 0.26);
    add_orchestral_strings(&mut buf, 23.2, 45.0, 9.5, 0.18);

    // Opening Bianzhong bell + sweeping Guzheng dawn mist.
    let bell = synth_bianzhong(note_hz(38.0), 7.5);
    buf.mix_mono_panned(0.05, &bell, 0.32, -0.18);
    add_guzheng_guazou_v2(&mut buf, 0.25, &d_scale, true, 1.3, 0.18, -0.68, 0.65, &mut rng);

    // Grounded Guqin bass anchor.
    for (t, m) in [(0.0, 38.0), (4.5, 45.0), (9.0, 43.0), (13.5, 40.0), (18.0, 47.0), (22.5, 45.0), (27.0, 38.0)] {
        qin(&mut buf, &mut rng, t, m, 4.4, GuqinStyle::SanYin, 0.0, 0.38, -0.32);
    }

    // Intimate Xiao opening (Qi).
    let xiao_open: [PhraseNote; 5] = [
        (1.8, 69.0, 1.9, -2.0, 10.0, 0.85),
        (3.7, 71.0, 1.4, 0.0, 8.0, 0.80),
        (5.1, 74.0, 2.3, -2.0, 12.0, 0.92),
        (7.7, 71.0, 1.3, 0.0, 8.0, 0.78),
        (9.0, 69.0, 1.8, 2.0, 10.0, 0.75),
    ];
    mix_flute_phrase(&mut buf, &xiao_open, false, 0.22, 0.34, &mut rng);

    // Expressive weeping Erhu solo rising into climax (Cheng -> Zhuan -> He).
    let erhu_main: [PhraseNote; 11] = [
        (9.8, 62.0, 1.8, -2.0, 14.0, 0.82),
        (11.6, 64.0, 1.3, 0.0, 12.0, 0.85),
        (12.9, 67.0, 2.2, -2.0, 16.0, 0.94),
        (15.1, 69.0, 1.6, 0.0, 15.0, 0.96),
        // Soaring Zhuan peak
        (16.9, 74.0, 2.0, -2.0, 18.0, 1.00),
        (18.9, 76.0, 2.4, -2.0, 20.0, 1.00),
        (21.3, 74.0, 1.5, 0.0, 16.0, 0.94),
        (22.8, 71.0, 1.7, 2.0, 14.0, 0.88),
        // Gentle He return
        (24.7, 69.0, 1.9, 0.0, 14.0, 0.84),
        (26.6, 64.0, 1.8, 0.0, 12.0, 0.76),
        (28.4, 62.0, 2.8, 2.0, 11.0, 0.72),
    ];
    mix_erhu_phrase(&mut buf, &erhu_main, -0.10, 0.38, &mut rng);

    // Heterophonic high Dizi doubling the peak phrase!
    let dizi_peak: [PhraseNote; 4] = [
        (17.1, 74.0, 1.8, -2.0, 11.0, 0.78),
        (19.0, 76.0, 2.2, -2.0, 12.0, 0.86),
        (21.3, 74.0, 1.5, 0.0, 10.0, 0.74),
        (22.9, 71.0, 1.9, 0.0, 10.0, 0.68),
    ];
    mix_flute_phrase(&mut buf, &dizi_peak, true, 0.34, 0.21, &mut rng);

    // Climax bronze gong + Guzheng cascade + closing FanYin harmonics.
    let gong = synth_luo_gong(note_hz(38.0), 4.5, &mut rng);
    buf.mix_mono_panned(16.7, &gong, 0.20, 0.12);
    add_guzheng_guazou_v2(&mut buf, 16.1, &d_scale, true, 1.0, 0.17, -0.62, 0.62, &mut rng);
    add_guzheng_guazou_v2(&mut buf, 29.8, &d_scale, false, 1.5, 0.15, 0.62, -0.62, &mut rng);
    qin(&mut buf, &mut rng, 29.6, 62.0, 2.8, GuqinStyle::FanYin, 0.0, 0.28, 0.44);
    qin(&mut buf, &mut rng, 30.8, 69.0, 2.6, GuqinStyle::FanYin, 0.0, 0.24, -0.40);
    let ch = synth_jade_chime(note_hz(74.0), 2.5);
    buf.mix_mono_panned(16.9, &ch, 0.14, 0.50);

    apply_mountain_hall_reverb(&mut buf, 0.38, 0.86, 0.34);
    finalize_v2_pcm(buf, loop_secs, 0.175)
}

/// 2. *Willow Canal Morning* (`v2_canal_town`, 28s, G Zhi sunny folk warmth).
fn compose_v2_canal_town() -> Vec<u8> {
    let loop_secs = 28.0;
    let mut buf = StereoBuf::new(((loop_secs + TAIL_SECS) * V2_SAMPLE_RATE as f32) as usize);
    let mut rng = LcgRng::new(8202);
    let g_scale = [55.0, 57.0, 59.0, 62.0, 64.0, 67.0, 69.0, 71.0, 74.0, 76.0];
    let roots = [43.0, 48.0, 45.0, 43.0, 43.0, 50.0, 48.0];
    let arp = [0.0, 7.0, 12.0, 16.0, 12.0, 7.0, 14.0, 12.0];

    for (bar, &root) in roots.iter().enumerate() {
        let bt = bar as f32 * 4.0;
        qin(&mut buf, &mut rng, bt, root, 2.4, GuqinStyle::SanYin, 0.0, 0.32, -0.34);
        let bz = synth_bangzi(note_hz(86.0), 0.09);
        buf.mix_mono_panned(bt + 1.0, &bz, 0.09, 0.52);
        buf.mix_mono_panned(bt + 3.0, &bz, 0.07, 0.55);
        for (k, &off) in arp.iter().enumerate() {
            let rub = (rng.next_unit() - 0.5) * 0.009;
            zheng(&mut buf, &mut rng, bt + k as f32 * 0.5 + rub, root + off, 1.2, 0.38, if k == 0 { 0.22 } else { 0.14 }, if k % 2 == 0 { 0.36 } else { -0.22 });
        }
        // Dancing Pipa counterpoint plucks on bars 1, 3, 5.
        if bar % 2 == 1 {
            for (po, off) in [(0.5_f32, 12.0), (1.0, 14.0), (1.5, 16.0), (2.25, 19.0), (3.0, 16.0)] {
                let p_s = synth_pipa(note_hz(root + off), 0.42, 0.55, &mut rng);
                buf.mix_mono_panned(bt + po, &p_s, 0.16, -0.38);
            }
        }
    }

    add_orchestral_strings(&mut buf, 11.5, 43.0, 9.5, 0.16);
    add_orchestral_strings(&mut buf, 20.0, 48.0, 8.5, 0.16);

    // Bright playful Dizi opening.
    let dizi: [PhraseNote; 10] = [
        (0.9, 67.0, 0.9, -2.0, 10.0, 0.86),
        (1.8, 69.0, 0.7, 0.0, 8.0, 0.82),
        (2.5, 71.0, 1.3, -2.0, 11.0, 0.92),
        (4.1, 74.0, 1.3, -2.0, 12.0, 0.96),
        (5.4, 71.0, 0.9, 0.0, 9.0, 0.84),
        (6.3, 69.0, 1.1, 0.0, 9.0, 0.80),
        (7.7, 67.0, 1.4, 2.0, 10.0, 0.86),
        (9.3, 64.0, 1.1, 0.0, 8.0, 0.78),
        (10.6, 67.0, 1.6, -2.0, 10.0, 0.88),
        (12.6, 71.0, 1.3, -2.0, 11.0, 0.90),
    ];
    mix_flute_phrase(&mut buf, &dizi, true, 0.24, 0.26, &mut rng);

    // Warm smiling Erhu answer taking over the second half.
    let erhu: [PhraseNote; 8] = [
        (14.5, 74.0, 1.4, -2.0, 14.0, 0.92),
        (15.9, 76.0, 1.1, 0.0, 13.0, 0.94),
        (17.0, 79.0, 1.9, -2.0, 16.0, 1.00),
        (19.1, 76.0, 1.2, 0.0, 13.0, 0.90),
        (20.3, 74.0, 1.4, 0.0, 14.0, 0.88),
        (21.9, 71.0, 1.3, 2.0, 12.0, 0.82),
        (23.2, 69.0, 1.5, 0.0, 13.0, 0.80),
        (24.7, 67.0, 2.3, -2.0, 12.0, 0.78),
    ];
    mix_erhu_phrase(&mut buf, &erhu, -0.14, 0.34, &mut rng);

    add_guzheng_guazou_v2(&mut buf, 13.5, &g_scale, true, 0.9, 0.14, -0.55, 0.55, &mut rng);
    add_guzheng_guazou_v2(&mut buf, 26.8, &g_scale, false, 1.0, 0.13, 0.55, -0.50, &mut rng);

    apply_mountain_hall_reverb(&mut buf, 0.30, 0.78, 0.36);
    finalize_v2_pcm(buf, loop_secs, 0.165)
}

/// 3. *Lanterns in the Rainy Inn* (`v2_rainy_inn`, 28s, A Yu smoky nocturnal Gu Long mood).
fn compose_v2_rainy_inn() -> Vec<u8> {
    let loop_secs = 28.0;
    let mut buf = StereoBuf::new(((loop_secs + TAIL_SECS) * V2_SAMPLE_RATE as f32) as usize);
    let mut rng = LcgRng::new(8303);

    add_orchestral_strings(&mut buf, 0.0, 45.0, 14.5, 0.16);
    add_orchestral_strings(&mut buf, 13.5, 40.0, 14.5, 0.16);

    // Close-mic brooding Guqin dialogue with expressive silk slides.
    let qin_line = [
        (0.2, 45.0, 4.2, GuqinStyle::SanYin, 0.0, 0.42, -0.30),
        (3.4, 52.0, 2.8, GuqinStyle::AnYin, -2.0, 0.36, 0.25),
        (6.8, 43.0, 4.0, GuqinStyle::SanYin, 0.0, 0.38, -0.32),
        (10.6, 57.0, 3.0, GuqinStyle::FanYin, 0.0, 0.28, 0.46),
        (14.0, 40.0, 4.4, GuqinStyle::SanYin, 0.0, 0.40, -0.28),
        (17.8, 55.0, 3.2, GuqinStyle::AnYin, 2.0, 0.34, 0.28),
        (21.4, 48.0, 3.8, GuqinStyle::SanYin, 0.0, 0.38, -0.30),
        (24.6, 64.0, 3.2, GuqinStyle::FanYin, 0.0, 0.28, 0.42),
    ];
    for (t, m, d, st, sl, g, p) in qin_line {
        qin(&mut buf, &mut rng, t, m, d, st, sl, g, p);
    }

    // Low intimate Xiao sighing by the window.
    let xiao: [PhraseNote; 5] = [
        (1.6, 64.0, 2.4, -2.0, 11.0, 0.86),
        (4.2, 67.0, 1.8, 0.0, 10.0, 0.82),
        (6.0, 69.0, 2.7, -2.0, 13.0, 0.90),
        (19.0, 67.0, 2.2, 2.0, 12.0, 0.80),
        (21.2, 64.0, 3.0, -2.0, 12.0, 0.78),
    ];
    mix_flute_phrase(&mut buf, &xiao, false, 0.28, 0.30, &mut rng);

    // Melancholic Erhu weeping counter-melody in the center.
    let erhu: [PhraseNote; 6] = [
        (9.2, 69.0, 2.0, -2.0, 18.0, 0.90),
        (11.2, 72.0, 2.3, -2.0, 20.0, 0.98),
        (13.5, 69.0, 1.8, 2.0, 17.0, 0.88),
        (15.3, 67.0, 2.1, 0.0, 16.0, 0.84),
        (23.0, 69.0, 2.0, -2.0, 18.0, 0.88),
        (25.0, 64.0, 2.6, 2.0, 14.0, 0.76),
    ];
    mix_erhu_phrase(&mut buf, &erhu, -0.14, 0.36, &mut rng);

    // Soft sparse rain-drop Guzheng plucks.
    for (t, m, p) in [(4.8, 72.0, 0.52), (8.9, 69.0, -0.46), (16.4, 74.0, 0.48), (22.2, 72.0, -0.44), (26.6, 69.0, 0.40)] {
        zheng(&mut buf, &mut rng, t, m, 1.8, 0.26, 0.16, p);
    }

    apply_mountain_hall_reverb(&mut buf, 0.40, 0.84, 0.38);
    finalize_v2_pcm(buf, loop_secs, 0.155)
}

/// 4. *Wandering the Mist-Cloaked Pass* (`v2_mountain_wandering`, 32s, A Yu cinematic sweep).
fn compose_v2_mountain_wandering() -> Vec<u8> {
    let loop_secs = 32.0;
    let mut buf = StereoBuf::new(((loop_secs + TAIL_SECS) * V2_SAMPLE_RATE as f32) as usize);
    let mut rng = LcgRng::new(8404);
    let a_scale = [52.0, 55.0, 57.0, 60.0, 62.0, 64.0, 67.0, 69.0, 72.0, 74.0, 76.0];

    add_orchestral_strings(&mut buf, 0.0, 45.0, 11.5, 0.24);
    add_orchestral_strings(&mut buf, 10.5, 40.0, 10.5, 0.26);
    add_orchestral_strings(&mut buf, 20.0, 48.0, 12.5, 0.28);
    add_orchestral_strings(&mut buf, 20.0, 55.0, 12.5, 0.18);

    // Wide Guqin horizon beats.
    for (t, m) in [(0.1, 45.0), (5.5, 43.0), (11.0, 40.0), (16.5, 45.0), (21.5, 48.0), (27.0, 45.0)] {
        qin(&mut buf, &mut rng, t, m, 4.8, GuqinStyle::SanYin, 0.0, 0.38, -0.34);
    }

    // Soaring cinematic Erhu theme (Crouching Tiger / Tale of Immortal horizon).
    let erhu: [PhraseNote; 10] = [
        (1.6, 69.0, 2.2, -2.0, 16.0, 0.90),
        (3.8, 72.0, 1.8, 0.0, 15.0, 0.92),
        (5.6, 74.0, 2.6, -2.0, 19.0, 1.00),
        (8.6, 72.0, 1.6, 0.0, 15.0, 0.88),
        (10.2, 69.0, 2.2, 2.0, 14.0, 0.84),
        (18.0, 69.0, 1.8, -2.0, 16.0, 0.90),
        (19.8, 74.0, 2.0, -2.0, 18.0, 0.98),
        (21.8, 76.0, 2.8, -2.0, 21.0, 1.00),
        (24.8, 72.0, 2.0, 0.0, 16.0, 0.88),
        (26.8, 69.0, 3.0, 2.0, 14.0, 0.82),
    ];
    mix_erhu_phrase(&mut buf, &erhu, -0.08, 0.40, &mut rng);

    // Answering Xiao echo across the canyon.
    let xiao: [PhraseNote; 4] = [
        (12.6, 64.0, 2.1, -2.0, 11.0, 0.82),
        (14.7, 67.0, 1.8, 0.0, 10.0, 0.84),
        (16.5, 69.0, 1.8, -2.0, 11.0, 0.78),
        (29.2, 64.0, 2.4, 2.0, 10.0, 0.74),
    ];
    mix_flute_phrase(&mut buf, &xiao, false, 0.34, 0.28, &mut rng);

    // Wind-like Guzheng guazou & distant mountain bell.
    add_guzheng_guazou_v2(&mut buf, 10.8, &a_scale, true, 1.25, 0.16, -0.64, 0.60, &mut rng);
    add_guzheng_guazou_v2(&mut buf, 20.6, &a_scale, true, 1.15, 0.17, 0.62, -0.60, &mut rng);
    let bell = synth_bianzhong(note_hz(45.0), 7.0);
    buf.mix_mono_panned(21.4, &bell, 0.20, 0.26);

    apply_mountain_hall_reverb(&mut buf, 0.42, 0.87, 0.33);
    finalize_v2_pcm(buf, loop_secs, 0.165)
}

/// 5. *Incense & Bronze Bell* (`v2_sect_daoist`, 32s, D Shang/Gong Daoist serenity).
fn compose_v2_sect_daoist() -> Vec<u8> {
    let loop_secs = 32.0;
    let mut buf = StereoBuf::new(((loop_secs + TAIL_SECS) * V2_SAMPLE_RATE as f32) as usize);
    let mut rng = LcgRng::new(8505);

    for (t, m, p) in [(0.1, 38.0, -0.22), (16.0, 45.0, 0.22)] {
        let b = synth_bianzhong(note_hz(m), 8.0);
        buf.mix_mono_panned(t, &b, 0.30, p);
    }
    for k in 0..8 {
        let t = 2.0 + k as f32 * 3.8;
        let bz = synth_bangzi(note_hz(if k % 3 == 0 { 74.0 } else { 79.0 }), 0.12);
        buf.mix_mono_panned(t, &bz, 0.08, 0.46);
    }

    add_orchestral_strings(&mut buf, 0.0, 38.0, 16.5, 0.18);
    add_orchestral_strings(&mut buf, 15.5, 45.0, 16.5, 0.18);

    // Pure Guqin SanYin + crystalline FanYin harmonics.
    let qin_notes = [
        (0.8, 50.0, 4.4, GuqinStyle::SanYin, 0.0, 0.42, -0.26),
        (4.2, 57.0, 3.8, GuqinStyle::FanYin, 0.0, 0.30, 0.44),
        (7.8, 52.0, 4.0, GuqinStyle::AnYin, -2.0, 0.36, -0.32),
        (11.6, 62.0, 3.6, GuqinStyle::FanYin, 0.0, 0.30, 0.48),
        (16.6, 45.0, 4.6, GuqinStyle::SanYin, 0.0, 0.40, -0.28),
        (20.6, 59.0, 3.6, GuqinStyle::AnYin, 2.0, 0.34, 0.30),
        (24.4, 69.0, 3.4, GuqinStyle::FanYin, 0.0, 0.28, -0.46),
        (28.0, 62.0, 3.8, GuqinStyle::FanYin, 0.0, 0.28, 0.42),
    ];
    for (t, m, d, st, sl, g, p) in qin_notes {
        qin(&mut buf, &mut rng, t, m, d, st, sl, g, p);
    }

    let xiao: [PhraseNote; 5] = [
        (5.4, 62.0, 3.0, -2.0, 10.0, 0.80),
        (8.6, 67.0, 2.6, 0.0, 9.0, 0.84),
        (18.8, 69.0, 3.0, -2.0, 11.0, 0.82),
        (21.8, 64.0, 2.6, 2.0, 9.0, 0.78),
        (25.8, 62.0, 3.4, 0.0, 9.0, 0.76),
    ];
    mix_flute_phrase(&mut buf, &xiao, false, 0.14, 0.28, &mut rng);

    for (t, m, p) in [(12.8, 74.0, -0.48), (27.6, 76.0, 0.48)] {
        let ch = synth_jade_chime(note_hz(m), 2.8);
        buf.mix_mono_panned(t, &ch, 0.15, p);
    }

    apply_mountain_hall_reverb(&mut buf, 0.46, 0.88, 0.36);
    finalize_v2_pcm(buf, loop_secs, 0.150)
}

/// 6. *Ten Thousand Blades at Dusk* (`v2_combat_pipa_duel`, 24s, E Yu fierce Wuxia duel).
fn compose_v2_combat_pipa_duel() -> Vec<u8> {
    let loop_secs = 24.0;
    let mut buf = StereoBuf::new(((loop_secs + TAIL_SECS) * V2_SAMPLE_RATE as f32) as usize);
    let mut rng = LcgRng::new(8606);
    let e_scale = [52.0, 55.0, 57.0, 59.0, 62.0, 64.0, 67.0, 69.0, 71.0, 74.0, 76.0];
    let roots = [40.0, 40.0, 43.0, 45.0, 40.0, 47.0, 45.0, 43.0, 40.0, 43.0, 45.0, 47.0];

    for (bar, &root) in roots.iter().enumerate() {
        let bt = bar as f32 * 2.0;
        // Thunderous syncopated Taigu war drums.
        for (off, hz, g) in [(0.0, 86.0, 0.50), (0.75, 74.0, 0.34), (1.0, 82.0, 0.42), (1.5, 92.0, 0.38)] {
            let d = synth_taigu(hz, 0.38, &mut rng);
            buf.mix_mono_panned(bt + off, &d, g, -0.06);
        }
        // Crisp Bangzi martial accent.
        for off in [0.5_f32, 1.25, 1.75] {
            let bz = synth_bangzi(note_hz(84.0), 0.07);
            buf.mix_mono_panned(bt + off, &bz, 0.14, 0.46);
        }
        // Galloping Pipa / Guzheng rhythmic drive.
        if bar % 2 == 0 {
            add_pipa_sao(&mut buf, bt, &[root + 12.0, root + 19.0, root + 24.0, root + 27.0], 0.24, -0.34, &mut rng);
            for k in 1..8 {
                let off = match k % 4 { 1 => 19.0, 2 => 24.0, 3 => 19.0, _ => 12.0 };
                let s = synth_pipa(note_hz(root + off), 0.35, 0.72, &mut rng);
                buf.mix_mono_panned(bt + k as f32 * 0.25, &s, 0.20, if k % 2 == 0 { -0.38 } else { 0.34 });
            }
        } else {
            // Blistering Pipa lunzhi tremolo roll!
            add_pipa_lunzhi(&mut buf, bt, root + 24.0, 1.0, 0.22, -0.32, &mut rng);
            add_pipa_lunzhi(&mut buf, bt + 1.0, root + 19.0, 0.9, 0.20, 0.30, &mut rng);
        }
    }

    // Metallic martial Bo cymbal splashes + bronze gong on section turns.
    for t in [0.0_f32, 8.0, 12.0, 20.0] {
        let bo = synth_bo_cymbal(0.55, &mut rng);
        buf.mix_mono_panned(t, &bo, 0.18, 0.22);
    }
    let gong = synth_luo_gong(note_hz(40.0), 3.2, &mut rng);
    buf.mix_mono_panned(12.0, &gong, 0.22, -0.10);

    // Fierce Dizi battle call.
    let dizi: [PhraseNote; 12] = [
        (0.5, 64.0, 0.72, -2.0, 12.0, 0.95),
        (1.22, 67.0, 0.50, 0.0, 9.0, 0.88),
        (1.72, 71.0, 1.05, -2.0, 14.0, 1.00),
        (3.0, 69.0, 0.75, 0.0, 10.0, 0.92),
        (3.75, 67.0, 0.50, 0.0, 8.0, 0.86),
        (4.25, 64.0, 1.05, 2.0, 12.0, 0.94),
        (6.0, 71.0, 0.72, -2.0, 12.0, 0.96),
        (6.72, 74.0, 0.62, 0.0, 10.0, 0.94),
        (7.34, 76.0, 1.25, -2.0, 14.0, 1.00),
        (9.0, 74.0, 0.75, 0.0, 11.0, 0.92),
        (9.75, 71.0, 0.75, 0.0, 11.0, 0.90),
        (10.5, 69.0, 1.20, 2.0, 12.0, 0.90),
    ];
    mix_flute_phrase(&mut buf, &dizi, true, 0.20, 0.28, &mut rng);

    // Heroic soaring Erhu taking the blazing second chorus!
    let erhu: [PhraseNote; 9] = [
        (12.2, 76.0, 0.95, -2.0, 18.0, 1.00),
        (13.15, 79.0, 0.85, 0.0, 17.0, 0.98),
        (14.0, 81.0, 1.25, -2.0, 20.0, 1.00),
        (15.25, 79.0, 0.80, 0.0, 16.0, 0.94),
        (16.05, 76.0, 0.95, 0.0, 16.0, 0.96),
        (17.0, 74.0, 1.15, 0.0, 16.0, 0.94),
        (18.5, 71.0, 1.05, -2.0, 15.0, 0.92),
        (19.55, 74.0, 0.95, 0.0, 16.0, 0.96),
        (20.5, 76.0, 1.85, -2.0, 20.0, 1.00),
    ];
    mix_erhu_phrase(&mut buf, &erhu, -0.10, 0.40, &mut rng);

    add_guzheng_guazou_v2(&mut buf, 11.3, &e_scale, true, 0.52, 0.19, -0.62, 0.62, &mut rng);
    add_guzheng_guazou_v2(&mut buf, 23.1, &e_scale, false, 0.65, 0.17, 0.62, -0.62, &mut rng);

    apply_mountain_hall_reverb(&mut buf, 0.24, 0.72, 0.36);
    finalize_v2_pcm(buf, loop_secs, 0.195)
}

/// 7. *Heavenly Tribulation* (`v2_boss_tribulation`, 24s, D Yu + flat-2 epic boss tension).
fn compose_v2_boss_tribulation() -> Vec<u8> {
    let loop_secs = 24.0;
    let mut buf = StereoBuf::new(((loop_secs + TAIL_SECS) * V2_SAMPLE_RATE as f32) as usize);
    let mut rng = LcgRng::new(8707);
    let d_dark = [50.0, 51.0, 53.0, 57.0, 58.0, 62.0, 63.0, 65.0, 69.0, 74.0];

    // Heavy ominous orchestral low string ostinato.
    for (t, m, d) in [(0.0, 38.0, 6.2), (6.0, 39.0, 6.2), (12.0, 41.0, 6.2), (18.0, 38.0, 6.4)] {
        add_orchestral_strings(&mut buf, t, m, d, 0.36);
        add_orchestral_strings(&mut buf, t, m + 7.0, d, 0.24);
    }

    // Thunderous Taigu war drums + colossal Luo gongs.
    for bar in 0..12 {
        let bt = bar as f32 * 2.0;
        let t1 = synth_taigu(64.0, 0.55, &mut rng);
        buf.mix_mono_panned(bt, &t1, 0.56, -0.05);
        let t2 = synth_taigu(70.0, 0.40, &mut rng);
        buf.mix_mono_panned(bt + 0.66, &t2, 0.36, 0.08);
        let t3 = synth_taigu(62.0, 0.48, &mut rng);
        buf.mix_mono_panned(bt + 1.33, &t3, 0.44, -0.10);
        if bar % 2 == 0 {
            add_pipa_lunzhi(&mut buf, bt + 0.25, if bar % 4 == 2 { 63.0 } else { 62.0 }, 1.5, 0.20, 0.36, &mut rng);
        } else {
            add_pipa_sao(&mut buf, bt, &[50.0, 57.0, 62.0, 65.0], 0.24, -0.34, &mut rng);
        }
    }
    for (t, m, g) in [(0.0, 38.0, 0.30), (12.0, 41.0, 0.32), (18.0, 38.0, 0.28)] {
        let lg = synth_luo_gong(note_hz(m), 4.2, &mut rng);
        buf.mix_mono_panned(t, &lg, g, 0.14);
    }
    for t in [6.0_f32, 12.0, 18.0] {
        let bo = synth_bo_cymbal(0.65, &mut rng);
        buf.mix_mono_panned(t, &bo, 0.22, -0.18);
    }

    // Tragic, furious soaring Erhu theme defying the heavens!
    let erhu: [PhraseNote; 10] = [
        (1.0, 69.0, 1.8, -1.0, 20.0, 0.96),
        (2.8, 70.0, 1.6, 0.0, 22.0, 1.00),
        (4.4, 74.0, 1.9, -2.0, 22.0, 1.00),
        (6.4, 75.0, 2.0, -1.0, 24.0, 1.00),
        (8.4, 74.0, 1.6, 0.0, 20.0, 0.95),
        (10.0, 69.0, 1.8, 2.0, 18.0, 0.92),
        (12.4, 77.0, 2.0, -2.0, 22.0, 1.00),
        (14.4, 74.0, 1.8, 0.0, 20.0, 0.96),
        (16.4, 75.0, 2.0, -1.0, 22.0, 0.98),
        (18.6, 74.0, 3.8, 2.0, 22.0, 0.94),
    ];
    mix_erhu_phrase(&mut buf, &erhu, 0.0, 0.44, &mut rng);

    add_guzheng_guazou_v2(&mut buf, 11.4, &d_dark, true, 0.55, 0.18, -0.66, 0.66, &mut rng);
    add_guzheng_guazou_v2(&mut buf, 22.8, &d_dark, false, 0.85, 0.18, 0.66, -0.66, &mut rng);

    apply_mountain_hall_reverb(&mut buf, 0.34, 0.80, 0.35);
    finalize_v2_pcm(buf, loop_secs, 0.200)
}

/// 8. *Thirty-Three Cloud Palaces* (`v2_celestial_palace`, 32s, G Lydian-Gong heavenly awe).
fn compose_v2_celestial_palace() -> Vec<u8> {
    let loop_secs = 32.0;
    let mut buf = StereoBuf::new(((loop_secs + TAIL_SECS) * V2_SAMPLE_RATE as f32) as usize);
    let mut rng = LcgRng::new(8808);
    let cel_scale = [55.0, 57.0, 59.0, 61.0, 62.0, 64.0, 67.0, 69.0, 71.0, 74.0, 76.0, 79.0];

    add_orchestral_strings(&mut buf, 0.0, 43.0, 12.0, 0.26);
    add_orchestral_strings(&mut buf, 0.0, 50.0, 12.0, 0.22);
    add_orchestral_strings(&mut buf, 10.5, 47.0, 11.5, 0.26);
    add_orchestral_strings(&mut buf, 10.5, 54.0, 11.5, 0.22);
    add_orchestral_strings(&mut buf, 20.5, 48.0, 12.0, 0.28);
    add_orchestral_strings(&mut buf, 20.5, 55.0, 12.0, 0.22);

    add_guzheng_guazou_v2(&mut buf, 0.2, &cel_scale, true, 1.35, 0.18, -0.70, 0.70, &mut rng);
    add_guzheng_guazou_v2(&mut buf, 10.8, &cel_scale, true, 1.25, 0.17, 0.66, -0.66, &mut rng);
    add_guzheng_guazou_v2(&mut buf, 21.0, &cel_scale, true, 1.30, 0.18, -0.68, 0.68, &mut rng);
    add_guzheng_guazou_v2(&mut buf, 30.2, &cel_scale, false, 1.40, 0.15, 0.66, -0.66, &mut rng);

    for (idx, (t, m)) in [
        (2.4, 67.0), (4.6, 71.0), (6.8, 74.0), (9.0, 79.0),
        (13.2, 69.0), (15.4, 74.0), (17.6, 78.0), (19.8, 81.0),
        (23.6, 71.0), (25.8, 74.0), (28.0, 79.0),
    ]
    .into_iter()
    .enumerate()
    {
        let pan = if idx % 2 == 0 { 0.50 } else { -0.50 };
        let ch = synth_jade_chime(note_hz(m), 3.0);
        buf.mix_mono_panned(t, &ch, 0.16, pan);
        qin(&mut buf, &mut rng, t + 0.4, m - 12.0, 2.8, GuqinStyle::FanYin, 0.0, 0.22, -pan * 0.8);
    }

    let dizi: [PhraseNote; 8] = [
        (2.0, 74.0, 2.0, -2.0, 11.0, 0.88),
        (4.0, 76.0, 1.7, 0.0, 10.0, 0.90),
        (5.7, 79.0, 2.4, -2.0, 13.0, 0.96),
        (8.1, 81.0, 1.9, 0.0, 11.0, 0.92),
        (12.6, 78.0, 2.2, -2.0, 12.0, 0.94),
        (14.8, 79.0, 1.8, 0.0, 11.0, 0.92),
        (16.6, 83.0, 2.6, -2.0, 13.0, 0.98),
        (19.2, 79.0, 2.0, 2.0, 11.0, 0.86),
    ];
    mix_flute_phrase(&mut buf, &dizi, true, 0.24, 0.25, &mut rng);

    let erhu: [PhraseNote; 5] = [
        (21.2, 74.0, 2.0, -2.0, 16.0, 0.92),
        (23.2, 76.0, 1.9, 0.0, 15.0, 0.94),
        (25.1, 79.0, 2.4, -2.0, 18.0, 1.00),
        (27.5, 76.0, 1.7, 0.0, 15.0, 0.88),
        (29.2, 74.0, 2.2, 2.0, 14.0, 0.82),
    ];
    mix_erhu_phrase(&mut buf, &erhu, -0.18, 0.34, &mut rng);

    apply_mountain_hall_reverb(&mut buf, 0.44, 0.87, 0.28);
    finalize_v2_pcm(buf, loop_secs, 0.168)
}

pub const V2_SAMPLE_SPECS: [(&str, f32); 8] = [
    ("v2_title_jade_peak", 32.0),
    ("v2_canal_town", 28.0),
    ("v2_rainy_inn", 28.0),
    ("v2_mountain_wandering", 32.0),
    ("v2_sect_daoist", 32.0),
    ("v2_combat_pipa_duel", 24.0),
    ("v2_boss_tribulation", 24.0),
    ("v2_celestial_palace", 32.0),
];

/// Render a complete seamlessly looping 32 kHz stereo 16-bit PCM V2 audition sample.
pub fn render_v2_sample_pcm(id: &str) -> Vec<u8> {
    match id {
        "v2_title_jade_peak" => compose_v2_title_jade_peak(),
        "v2_canal_town" => compose_v2_canal_town(),
        "v2_rainy_inn" => compose_v2_rainy_inn(),
        "v2_mountain_wandering" => compose_v2_mountain_wandering(),
        "v2_sect_daoist" => compose_v2_sect_daoist(),
        "v2_combat_pipa_duel" => compose_v2_combat_pipa_duel(),
        "v2_boss_tribulation" => compose_v2_boss_tribulation(),
        "v2_celestial_palace" => compose_v2_celestial_palace(),
        _ => compose_v2_title_jade_peak(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::Instant;

    fn write_wav_stereo_16(path: &std::path::Path, pcm: &[u8], sample_rate: u32) {
        let data_len = pcm.len() as u32;
        let mut bytes = Vec::with_capacity(44 + pcm.len());
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVE");
        bytes.extend_from_slice(b"fmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        bytes.extend_from_slice(&2u16.to_le_bytes()); // stereo
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(sample_rate * 4).to_le_bytes());
        bytes.extend_from_slice(&4u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        bytes.extend_from_slice(pcm);
        std::fs::write(path, bytes).expect("write wav");
    }

    #[test]
    fn all_eight_v2_music_samples_pass_dsp_quality_gates() {
        for (id, expected_secs) in V2_SAMPLE_SPECS {
            let t0 = Instant::now();
            let pcm = render_v2_sample_pcm(id);
            let ms = t0.elapsed().as_millis();
            assert_eq!(pcm.len() % 4, 0, "{id}: len must be multiple of 4");
            let frames = pcm.len() / 4;
            let expected_frames = (expected_secs * V2_SAMPLE_RATE as f32) as usize;
            assert_eq!(frames, expected_frames, "{id}: unexpected frame count");

            let mut peak = 0.0_f32;
            let mut sum_sq = 0.0_f64;
            let mut diff_sq = 0.0_f64;
            let (mut fl, mut fr, mut ll, mut lr) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
            for i in 0..frames {
                let sl = i16::from_le_bytes([pcm[i * 4], pcm[i * 4 + 1]]) as f32 / 32767.0;
                let sr = i16::from_le_bytes([pcm[i * 4 + 2], pcm[i * 4 + 3]]) as f32 / 32767.0;
                assert!(sl.is_finite() && sr.is_finite(), "{id}: non-finite sample");
                peak = peak.max(sl.abs()).max(sr.abs());
                sum_sq += (sl as f64) * (sl as f64) + (sr as f64) * (sr as f64);
                let d = (sl - sr) as f64;
                diff_sq += d * d;
                if i == 0 {
                    fl = sl;
                    fr = sr;
                }
                if i + 1 == frames {
                    ll = sl;
                    lr = sr;
                }
            }
            let rms = (sum_sq / (frames * 2) as f64).sqrt();
            let stereo_diff = (diff_sq / frames as f64).sqrt();
            let seam_jump = (ll - fl).abs().max((lr - fr).abs());
            println!(
                "[MusicV2] id={id:<22} dur={expected_secs:.0}s render={ms:>3}ms peak={peak:.3} rms={rms:.3} stereo_diff={stereo_diff:.3} seam_jump={seam_jump:.4}"
            );
            assert!((0.40..=0.95).contains(&peak), "{id}: peak {peak:.3} out of range");
            assert!((0.08..=0.26).contains(&rms), "{id}: rms {rms:.3} out of range");
            assert!(stereo_diff > 0.015, "{id}: stereo_diff {stereo_diff:.3} too narrow");
            assert!(seam_jump < 0.05, "{id}: seam jump {seam_jump:.4} too large");
        }
    }

    #[test]
    #[ignore]
    fn export_music_audition_wavs() {
        let out_dir = std::env::var_os("XIANLU_MUSIC_AUDITION_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("xianlu_music_audition"));
        std::fs::create_dir_all(&out_dir).expect("create music_samples dir");
        for (id, _) in V2_SAMPLE_SPECS {
            let pcm = render_v2_sample_pcm(id);
            let p = out_dir.join(format!("{id}.wav"));
            write_wav_stereo_16(&p, &pcm, V2_SAMPLE_RATE);
            println!("EXPORTED {} ({} bytes)", p.display(), pcm.len() + 44);
        }
        for mood in ["title", "combat"] {
            let pcm = crate::music_synth::render_music_track_pcm(mood);
            let p = out_dir.join(format!("current_{mood}.wav"));
            write_wav_stereo_16(&p, &pcm, crate::music_synth::MUSIC_SAMPLE_RATE);
            println!("EXPORTED {} ({} bytes)", p.display(), pcm.len() + 44);
        }
    }
}
