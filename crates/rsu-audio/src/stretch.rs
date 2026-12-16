//! Real-time, zero-allocation WSOLA (Waveform Similarity Overlap-Add) time
//! stretcher and pitch shifter for 48 kHz interleaved stereo audio.
//!
//! Uses a 50%-overlap Hann window (`W = 2048`, `Hs = 1024`, ~21.3 ms hop at
//! 48 kHz) with two-stage coarse-to-fine normalized cross-correlation to align
//! grain phases and avoid comb-filtering or metallic artifacts.
//!
//! All scratch buffers are allocated once in [`TimeStretcher::new`]; the hot
//! [`TimeStretcher::process_from`] path performs zero heap allocations and is
//! safe to call from the real-time audio callback.

use crate::CHANNELS;

/// Synthesis hop size in output frames (~21.3 ms at 48 kHz).
pub const HALF_WIN: usize = 1024;
/// Full Hann window length in output frames (~42.7 ms at 48 kHz).
pub const WIN_LEN: usize = HALF_WIN * 2;
/// WSOLA search radius in source frames (±10.7 ms at 48 kHz).
const SEARCH_RADIUS: usize = 512;
/// Correlation template length in source frames (~10.7 ms at 48 kHz).
const CORR_LEN: usize = 512;
/// Coarse search step in source frames.
const COARSE_STEP: usize = 4;
/// Tolerance for detecting pass-through / pure-resampling modes.
const EPS: f64 = 1e-6;

/// Preallocated, real-time-safe stereo WSOLA time-stretcher and pitch-shifter.
pub struct TimeStretcher {
    tempo: f64,
    pitch: f64,
    /// Rising half of the periodic Hann window (`0..HALF_WIN`).
    /// For 50% overlap, `hann[i] + hann[HALF_WIN + i] == 1.0`, so the falling
    /// half is simply `1.0 - hann[i]`.
    hann: Box<[f32; HALF_WIN]>,
    /// Scratch buffer for the natural-continuation correlation template (mono).
    template: Box<[f32; CORR_LEN]>,
    /// Scratch buffer for the search window around `s_nom` (mono).
    search_buf: Box<[f32; CORR_LEN + 2 * SEARCH_RADIUS]>,
    /// Outgoing grain (fading out from 1.0 to 0.0 over `HALF_WIN` frames).
    grain_a_pos: f64,
    grain_a_step: f64,
    /// Incoming grain (fading in from 0.0 to 1.0 over `HALF_WIN` frames).
    grain_b_pos: f64,
    grain_b_step: f64,
    /// Current position within the active hop (`0..HALF_WIN`).
    hop_pos: usize,
    /// Whether the active grains have been seeded for the current segment.
    initialized: bool,
    /// Earliest source frame we are allowed to read for the current segment
    /// (prevents reading behind a fresh seek point in a streaming ring).
    min_src_pos: i64,
}

impl Default for TimeStretcher {
    fn default() -> Self {
        Self::new()
    }
}

impl TimeStretcher {
    /// Allocate fixed scratch buffers and precompute the Hann window.
    pub fn new() -> Self {
        let mut hann = Box::new([0.0f32; HALF_WIN]);
        for (i, w) in hann.iter_mut().enumerate() {
            let phase = std::f64::consts::TAU * i as f64 / WIN_LEN as f64;
            *w = (0.5 * (1.0 - phase.cos())) as f32;
        }
        TimeStretcher {
            tempo: 1.0,
            pitch: 1.0,
            hann,
            template: Box::new([0.0; CORR_LEN]),
            search_buf: Box::new([0.0; CORR_LEN + 2 * SEARCH_RADIUS]),
            grain_a_pos: 0.0,
            grain_a_step: 1.0,
            grain_b_pos: 0.0,
            grain_b_step: 1.0,
            hop_pos: 0,
            initialized: false,
            min_src_pos: 0,
        }
    }

    /// Set playback tempo multiplier (source frames per output frame).
    pub fn set_tempo(&mut self, tempo: f64) {
        self.tempo = tempo.clamp(0.05, 8.0);
    }

    /// Set pitch multiplier (output frequency / input frequency).
    pub fn set_pitch(&mut self, pitch: f64) {
        self.pitch = pitch.clamp(0.25, 4.0);
    }

    pub fn tempo(&self) -> f64 {
        self.tempo
    }

    pub fn pitch(&self) -> f64 {
        self.pitch
    }

    /// True when tempo ≈ 1.0 and pitch ≈ 1.0 (bit-exact copy when aligned).
    #[inline]
    pub fn is_passthrough(&self) -> bool {
        (self.tempo - 1.0).abs() < EPS && (self.pitch - 1.0).abs() < EPS
    }

    /// True when pitch ≈ tempo (pure resampling, e.g. Nightcore, zero OLA coloration).
    #[inline]
    pub fn is_pure_resample(&self) -> bool {
        (self.tempo - self.pitch).abs() < EPS
    }

    /// Reset active grain state. Call on seek, track switch, or pause.
    pub fn reset(&mut self) {
        self.initialized = false;
        self.hop_pos = 0;
    }

    /// Render `out.len() / CHANNELS` stereo frames starting at timeline track
    /// position `track_pos`, reading source frames via `get_frame`.
    ///
    /// Zero heap allocations; real-time safe.
    pub fn process_from<F>(&mut self, track_pos: f64, gain: f32, out: &mut [f32], mut get_frame: F)
    where
        F: FnMut(i64) -> [f32; 2],
    {
        // Fast path 1: 1.0x tempo and 1.0x pitch on whole frames -> straight copy.
        if self.is_passthrough() && track_pos.fract() == 0.0 {
            self.reset();
            let base = track_pos as i64;
            for (i, frame) in out.chunks_exact_mut(CHANNELS).enumerate() {
                let p = base + i as i64;
                if p >= 0 {
                    let [l, r] = get_frame(p);
                    frame[0] = l * gain;
                    frame[1] = r * gain;
                }
            }
            return;
        }

        // Fast path 2: pure resampling (pitch == tempo, e.g. classic speed / Nightcore).
        if self.is_pure_resample() {
            self.reset();
            let rate = self.tempo;
            for (i, frame) in out.chunks_exact_mut(CHANNELS).enumerate() {
                let p = track_pos + i as f64 * rate;
                if p < 0.0 {
                    continue;
                }
                let k = p as i64;
                let f = p.fract() as f32;
                let a = get_frame(k);
                let b = get_frame(k + 1);
                frame[0] = (a[0] + (b[0] - a[0]) * f) * gain;
                frame[1] = (a[1] + (b[1] - a[1]) * f) * gain;
            }
            return;
        }

        // General path: WSOLA Hann-windowed overlap-add.
        let tempo = self.tempo;
        let pitch = self.pitch;

        if !self.initialized {
            let start = if (pitch - 1.0).abs() < EPS { track_pos.round() } else { track_pos };
            self.grain_a_pos = start;
            self.grain_a_step = pitch;
            self.grain_b_pos = start;
            self.grain_b_step = pitch;
            self.hop_pos = 0;
            self.min_src_pos = track_pos.floor().max(0.0) as i64;
            self.initialized = true;
        }

        let min_pos = self.min_src_pos;
        for (i, frame) in out.chunks_exact_mut(CHANNELS).enumerate() {
            if self.hop_pos >= HALF_WIN {
                let cur_track_pos = track_pos + i as f64 * tempo;
                self.advance_hop(cur_track_pos, &mut get_frame);
            }

            let w_in = self.hann[self.hop_pos];
            let w_out = 1.0 - w_in;

            let sa = sample_frame(self.grain_a_pos, self.grain_a_step, min_pos, &mut get_frame);
            let sb = sample_frame(self.grain_b_pos, self.grain_b_step, min_pos, &mut get_frame);

            frame[0] = (sa[0] * w_out + sb[0] * w_in) * gain;
            frame[1] = (sa[1] * w_out + sb[1] * w_in) * gain;

            self.grain_a_pos += self.grain_a_step;
            self.grain_b_pos += self.grain_b_step;
            self.hop_pos += 1;
        }
    }

    /// Convenience helper for processing from an interleaved stereo slice.
    pub fn process_slice(&mut self, input: &[f32], start_pos: f64, out: &mut [f32]) {
        let len = (input.len() / CHANNELS) as i64;
        self.process_from(start_pos, 1.0, out, |p| {
            if p >= 0 && p < len {
                let idx = p as usize * CHANNELS;
                [input[idx], input[idx + 1]]
            } else {
                [0.0; 2]
            }
        });
    }

    /// Finish the outgoing grain, promote the incoming grain, and use WSOLA
    /// cross-correlation to place the next incoming grain in phase.
    fn advance_hop<F>(&mut self, cur_track_pos: f64, get_frame: &mut F)
    where
        F: FnMut(i64) -> [f32; 2],
    {
        // Incoming grain reached its peak (weight 1.0); it now becomes the outgoing grain.
        self.grain_a_pos = self.grain_b_pos;
        self.grain_a_step = self.grain_b_step;
        self.hop_pos = 0;

        let tempo = self.tempo;
        let pitch = self.pitch;

        // Center the new grain so its Hann peak (HALF_WIN output frames from now)
        // aligns with the exact timeline position `cur_track_pos + HALF_WIN * tempo`.
        let s_nom = cur_track_pos + HALF_WIN as f64 * (tempo - pitch);
        let s_nom_i = s_nom.round() as i64;
        let s_nat_i = self.grain_a_pos.round() as i64;

        let best_delta = self.find_best_delta(s_nat_i, s_nom_i, get_frame);

        // Preserve fractional phase alignment when pitch != 1.0; keep exact
        // integer positions when pitch == 1.0 to avoid interpolation blur.
        self.grain_b_pos = if (pitch - 1.0).abs() < EPS {
            (s_nom_i + best_delta) as f64
        } else {
            s_nom + best_delta as f64
        };
        self.grain_b_step = pitch;
    }

    /// Two-stage coarse-to-fine normalized cross-correlation search over
    /// `[-SEARCH_RADIUS, +SEARCH_RADIUS]`.
    fn find_best_delta<F>(&mut self, s_nat: i64, s_nom: i64, get_frame: &mut F) -> i64
    where
        F: FnMut(i64) -> [f32; 2],
    {
        let min_delta = (-(SEARCH_RADIUS as i64)).max(self.min_src_pos - s_nom).min(0);
        let max_delta = SEARCH_RADIUS as i64;
        if min_delta >= max_delta {
            return 0;
        }

        // Fill mono template from the natural continuation `s_nat..s_nat+CORR_LEN`.
        let mut energy_a = 0.0f32;
        for (j, slot) in self.template.iter_mut().enumerate() {
            let p = s_nat + j as i64;
            let m = if p >= self.min_src_pos {
                let f = get_frame(p);
                0.5 * (f[0] + f[1])
            } else {
                0.0
            };
            *slot = m;
            energy_a += m * m;
        }
        if energy_a < 1e-10 {
            return 0;
        }

        // Fill mono search buffer for `[s_nom + min_delta, s_nom + max_delta + CORR_LEN)`.
        let base_p = s_nom - SEARCH_RADIUS as i64;
        let start_off = (min_delta + SEARCH_RADIUS as i64) as usize;
        let end_off = (max_delta + SEARCH_RADIUS as i64) as usize + CORR_LEN;
        for off in start_off..end_off {
            let p = base_p + off as i64;
            self.search_buf[off] = if p >= self.min_src_pos {
                let f = get_frame(p);
                0.5 * (f[0] + f[1])
            } else {
                0.0
            };
        }

        // Stage 1: coarse search.
        let mut best_coarse = 0i64;
        let mut best_score = f32::NEG_INFINITY;
        let mut d = min_delta;
        while d <= max_delta {
            let off = (d + SEARCH_RADIUS as i64) as usize;
            let score = ncc_score(&self.template[..], &self.search_buf[off..off + CORR_LEN], 4, d);
            if score > best_score {
                best_score = score;
                best_coarse = d;
            }
            d += COARSE_STEP as i64;
        }

        // Stage 2: fine search around the best coarse candidate.
        let fine_lo = (best_coarse - COARSE_STEP as i64).max(min_delta);
        let fine_hi = (best_coarse + COARSE_STEP as i64).min(max_delta);
        let mut best_delta = best_coarse;
        best_score = f32::NEG_INFINITY;
        for d in fine_lo..=fine_hi {
            let off = (d + SEARCH_RADIUS as i64) as usize;
            let score = ncc_score(&self.template[..], &self.search_buf[off..off + CORR_LEN], 2, d);
            if score > best_score {
                best_score = score;
                best_delta = d;
            }
        }
        best_delta
    }
}

/// Normalized cross-correlation score with a tiny preference for smaller
/// `|delta|` to break ties on periodic or constant waveforms.
#[inline]
fn ncc_score(template: &[f32], candidate: &[f32], stride: usize, delta: i64) -> f32 {
    let mut dot = 0.0f32;
    let mut energy_b = 0.0f32;
    let mut j = 0;
    while j < CORR_LEN {
        let a = template[j];
        let b = candidate[j];
        dot += a * b;
        energy_b += b * b;
        j += stride;
    }
    let norm = (energy_b + 1e-12).sqrt();
    let penalty = 1e-4 * (delta.unsigned_abs() as f32 / SEARCH_RADIUS as f32);
    dot / norm - penalty
}

/// Read a stereo frame at fractional source position `pos`.
/// Uses direct lookup when `step ≈ 1.0` and `pos` is integral, and 4-point
/// Catmull-Rom cubic Hermite interpolation otherwise.
#[inline]
fn sample_frame<F>(pos: f64, step: f64, min_pos: i64, get_frame: &mut F) -> [f32; 2]
where
    F: FnMut(i64) -> [f32; 2],
{
    if pos < 0.0 {
        return [0.0; 2];
    }
    let k = pos.floor() as i64;
    let frac = (pos - k as f64) as f32;
    if frac == 0.0 && (step - 1.0).abs() < EPS {
        return if k >= min_pos { get_frame(k) } else { [0.0; 2] };
    }
    let p0 = (k - 1).max(min_pos);
    let p1 = k.max(min_pos);
    let p2 = (k + 1).max(min_pos);
    let p3 = (k + 2).max(min_pos);
    let y0 = if k >= 1 { get_frame(p0) } else { [0.0; 2] };
    let y1 = get_frame(p1);
    let y2 = get_frame(p2);
    let y3 = get_frame(p3);
    [hermite(y0[0], y1[0], y2[0], y3[0], frac), hermite(y0[1], y1[1], y2[1], y3[1], frac)]
}

#[inline]
fn hermite(y0: f32, y1: f32, y2: f32, y3: f32, t: f32) -> f32 {
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + c0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SAMPLE_RATE;

    /// Generate an interleaved stereo sine wave at `freq` Hz.
    fn stereo_sine(freq: f64, frames: usize) -> Vec<f32> {
        (0..frames)
            .flat_map(|n| {
                let s = (std::f64::consts::TAU * freq * n as f64 / SAMPLE_RATE as f64).sin() as f32 * 0.7;
                [s, s]
            })
            .collect()
    }

    /// Estimate the dominant frequency of a mono channel using upward zero-crossings.
    fn estimate_freq_hz(stereo: &[f32], skip_frames: usize) -> f64 {
        let frames = stereo.len() / CHANNELS;
        assert!(frames > skip_frames + 1000);
        let mut crossings = Vec::new();
        for i in skip_frames..(frames - 1) {
            let a = stereo[i * CHANNELS];
            let b = stereo[(i + 1) * CHANNELS];
            if a <= 0.0 && b > 0.0 {
                let frac = -a / (b - a);
                crossings.push(i as f64 + frac as f64);
            }
        }
        assert!(crossings.len() >= 10, "too few zero-crossings: {}", crossings.len());
        let periods = (crossings.len() - 1) as f64;
        let span = crossings.last().unwrap() - crossings.first().unwrap();
        SAMPLE_RATE as f64 * periods / span
    }

    fn rms(stereo: &[f32]) -> f32 {
        let sum: f32 = stereo.iter().map(|s| s * s).sum();
        (sum / stereo.len() as f32).sqrt()
    }

    #[test]
    fn passthrough_at_unity_is_bit_exact() {
        let src = stereo_sine(440.0, 4096);
        let mut ts = TimeStretcher::new();
        assert!(ts.is_passthrough());
        let mut out = vec![0.0f32; src.len()];
        ts.process_slice(&src, 0.0, &mut out);
        assert_eq!(out, src);
    }

    #[test]
    fn pitch_preserving_stretch_at_dt_and_ht_preserves_frequency_and_duration() {
        let freq = 440.0;
        // 3 seconds of 440 Hz sine wave.
        let src_frames = SAMPLE_RATE as usize * 3;
        let src = stereo_sine(freq, src_frames);

        for tempo in [1.5, 0.75] {
            let mut ts = TimeStretcher::new();
            ts.set_tempo(tempo);
            ts.set_pitch(1.0);
            assert!(!ts.is_passthrough());
            assert!(!ts.is_pure_resample());

            // Expected output duration is src_frames / tempo.
            let out_frames = (src_frames as f64 / tempo).floor() as usize;
            let mut out = vec![0.0f32; out_frames * CHANNELS];

            // Process in realistic 256-frame audio callback blocks.
            let block = 256;
            let mut pos = 0.0f64;
            let mut cursor = 0;
            while cursor < out_frames {
                let n = block.min(out_frames - cursor);
                ts.process_slice(&src, pos, &mut out[cursor * CHANNELS..(cursor + n) * CHANNELS]);
                pos += n as f64 * tempo;
                cursor += n;
            }

            // All samples finite and bounded.
            assert!(out.iter().all(|s| s.is_finite() && s.abs() <= 1.2));
            // Non-silent with reasonable RMS (input RMS is 0.7 / sqrt(2) ≈ 0.495).
            let r = rms(&out[2048 * CHANNELS..(out_frames - 2048) * CHANNELS]);
            assert!(r > 0.35 && r < 0.65, "tempo={tempo}: unexpected RMS {r}");

            // Fundamental frequency preserved near 440 Hz!
            let est = estimate_freq_hz(&out[..(out_frames - 2048) * CHANNELS], 2048);
            assert!(
                (est - freq).abs() < 5.0,
                "tempo={tempo}: expected ~{freq} Hz, got {est:.2} Hz"
            );

            // Duration ratio check: timeline reached the end of the source.
            assert!((pos - src_frames as f64).abs() < tempo * 2.0);
        }
    }

    #[test]
    fn explicit_pitch_shift_changes_fundamental_frequency() {
        let freq = 440.0;
        let src = stereo_sine(freq, SAMPLE_RATE as usize * 2);

        for pitch in [1.5, 0.75, 1.25] {
            let mut ts = TimeStretcher::new();
            ts.set_tempo(1.0);
            ts.set_pitch(pitch);

            let out_frames = SAMPLE_RATE as usize;
            let mut out = vec![0.0f32; out_frames * CHANNELS];
            let block = 256;
            let mut pos = 0.0;
            let mut cursor = 0;
            while cursor < out_frames {
                let n = block.min(out_frames - cursor);
                ts.process_slice(&src, pos, &mut out[cursor * CHANNELS..(cursor + n) * CHANNELS]);
                pos += n as f64;
                cursor += n;
            }

            assert!(out.iter().all(|s| s.is_finite() && s.abs() <= 1.2));
            let est = estimate_freq_hz(&out, 4096);
            let expected = freq * pitch;
            assert!(
                (est - expected).abs() < expected * 0.02,
                "pitch={pitch}: expected ~{expected:.1} Hz, got {est:.1} Hz"
            );
        }
    }

    #[test]
    fn pure_resample_mode_shifts_pitch_with_tempo() {
        let freq = 440.0;
        let src = stereo_sine(freq, SAMPLE_RATE as usize * 3);
        let mut ts = TimeStretcher::new();
        ts.set_tempo(1.5);
        ts.set_pitch(1.5);
        assert!(ts.is_pure_resample());

        let out_frames = SAMPLE_RATE as usize;
        let mut out = vec![0.0f32; out_frames * CHANNELS];
        ts.process_slice(&src, 0.0, &mut out);
        let est = estimate_freq_hz(&out, 1024);
        assert!((est - 660.0).abs() < 2.0, "expected ~660 Hz, got {est:.2} Hz");
    }
}
