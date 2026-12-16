//! Pure-Rust osu!standard Star Rating, Strain Graph, and Performance Points
//! (PP) calculator supporting all mods, difficulty overrides, and custom rates.

use std::f64::consts::PI;

use crate::chart::{Chart, ObjectKind};
use crate::game::Summary;
use crate::{from_fx, mods, FX_ONE};

/// Section duration in milliseconds (real time) for strain peak sampling.
const SECTION_LEN_MS: f64 = 400.0;
/// Minimum clamped delta time in milliseconds for strain stability.
const MIN_DELTA_MS: f64 = 25.0;
/// Normalized circle radius reference in osu!standard difficulty.
const NORMALIZED_RADIUS: f64 = 52.0;
/// Single-spacing distance threshold for speed evaluation (normalized px).
const SINGLE_SPACING_THRESHOLD: f64 = 125.0;
/// Minimum speed bonus interval threshold (ms) for high-BPM streams/DT.
const MIN_SPEED_BONUS_MS: f64 = 75.0;

const AIM_DECAY_BASE: f64 = 0.15;
const SPEED_DECAY_BASE: f64 = 0.30;
const FL_DECAY_BASE: f64 = 0.15;

const AIM_SKILL_MULTIPLIER: f64 = 23.55;
const SPEED_SKILL_MULTIPLIER: f64 = 1375.0;
const FL_SKILL_MULTIPLIER: f64 = 15.0;

const DIFFICULTY_MULTIPLIER: f64 = 0.0675;
const STAR_RATING_BASE_SCALE: f64 = 1.15;
const PEAK_DECAY_WEIGHT: f64 = 0.9;

/// Precomputed difficulty attributes for a chart at a specific mod/rate
/// configuration.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DifficultyAttributes {
    pub stars: f64,
    pub aim: f64,
    pub speed: f64,
    pub flashlight: f64,
    pub slider_factor: f64,
    pub speed_note_count: f64,
    pub max_combo: u32,
    pub n_circles: u32,
    pub n_sliders: u32,
    pub n_spinners: u32,
    /// Per-section combined strain peaks (400 ms buckets) for the Strain Graph.
    pub strain_peaks: Vec<f32>,
}

/// Performance Points breakdown for a score or live state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Performance {
    pub pp: f64,
    pub aim_pp: f64,
    pub speed_pp: f64,
    pub acc_pp: f64,
    pub fl_pp: f64,
}

#[inline]
fn effective_rate(game_mods: u32, rate: f64) -> f64 {
    if rate.is_finite() && rate > 0.0 {
        rate.max(0.01)
    } else {
        mods::speed(game_mods)
    }
}

#[inline]
fn sanitize_non_neg(v: f64) -> f64 {
    if v.is_finite() && v > 0.0 {
        v
    } else {
        0.0
    }
}

/// Accumulates 400 ms section peaks for a single strain skill.
struct SkillTracker {
    decay_base: f64,
    current_strain: f64,
    current_section_peak: f64,
    peaks: Vec<f64>,
}

impl SkillTracker {
    fn new(decay_base: f64) -> Self {
        Self {
            decay_base,
            current_strain: 0.0,
            current_section_peak: 0.0,
            peaks: Vec::new(),
        }
    }

    fn save_peak_and_start_section(&mut self, section_end_ms: f64, prev_time_ms: f64) {
        self.peaks.push(self.current_section_peak);
        let dt_s = ((section_end_ms - prev_time_ms).max(0.0)) / 1000.0;
        self.current_section_peak = self.current_strain * self.decay_base.powf(dt_s);
    }

    fn push_strain(&mut self, delta_s: f64, added_strain: f64) -> f64 {
        self.current_strain *= self.decay_base.powf(delta_s);
        self.current_strain += added_strain;
        if self.current_strain > self.current_section_peak {
            self.current_section_peak = self.current_strain;
        }
        self.current_strain
    }

    fn finish_peak(&mut self) {
        self.peaks.push(self.current_section_peak);
    }

    fn difficulty_value(&self) -> f64 {
        if self.peaks.is_empty() {
            return 0.0;
        }
        let mut sorted = self.peaks.clone();
        sorted.sort_by(|a, b| b.total_cmp(a));
        let mut difficulty = 0.0;
        let mut weight = 1.0;
        for peak in sorted {
            if peak > 0.0 {
                difficulty += peak * weight;
                weight *= PEAK_DECAY_WEIGHT;
            }
        }
        difficulty
    }
}

struct ObjGeom {
    start_ms: f64,
    start_x: f64,
    start_y: f64,
    end_x: f64,
    end_y: f64,
    is_spinner: bool,
    travel_dist_norm: f64,
    travel_time_ms: f64,
}

impl DifficultyAttributes {
    pub fn compute(chart: &Chart, game_mods: u32, rate: f64) -> Self {
        let rate = effective_rate(game_mods, rate);

        let mut n_circles = 0u32;
        let mut n_sliders = 0u32;
        let mut n_spinners = 0u32;
        let mut max_combo = 0u32;

        for o in &chart.objects {
            match o.kind {
                ObjectKind::Circle => {
                    n_circles += 1;
                    max_combo += 1;
                }
                ObjectKind::Slider => {
                    n_sliders += 1;
                    let s = chart.slider(o);
                    max_combo += 1 + s.nested_len;
                }
                ObjectKind::Spinner => {
                    n_spinners += 1;
                    max_combo += 1;
                }
            }
        }

        if chart.objects.len() < 2 {
            return Self {
                stars: 0.0,
                aim: 0.0,
                speed: 0.0,
                flashlight: 0.0,
                slider_factor: 1.0,
                speed_note_count: 0.0,
                max_combo,
                n_circles,
                n_sliders,
                n_spinners,
                strain_peaks: Vec::new(),
            };
        }

        // Circle radius normalization (52.0 / radius_px) with small-circle bonus.
        let radius_px = (from_fx(chart.radius) as f64).max(1.0);
        let follow_radius_px = (from_fx(chart.follow_radius) as f64).max(radius_px);
        let mut scaling_factor = NORMALIZED_RADIUS / radius_px;
        if radius_px < 30.0 {
            let small_circle_bonus = (30.0 - radius_px).min(5.0) / 50.0;
            scaling_factor *= 1.0 + small_circle_bonus;
        }

        let has_fl = game_mods & mods::FLASHLIGHT != 0;
        let preempt_ms = ((chart.preempt as f64 / 1000.0) / rate).clamp(150.0, 2400.0);
        let fl_preempt_factor = (1200.0 / preempt_ms).powf(0.25);

        // Precompute normalized geometry per hit object.
        let mut geoms = Vec::with_capacity(chart.objects.len());
        for o in &chart.objects {
            let start_ms = (o.t as f64 / 1000.0) / rate;
            let sx = from_fx(o.x) as f64 * scaling_factor;
            let sy = from_fx(o.y) as f64 * scaling_factor;
            let (ex, ey, travel_dist_norm, travel_time_ms) = match o.kind {
                ObjectKind::Slider => {
                    let (end_fx_x, end_fx_y) = chart.slider_end_position(o);
                    let ex = from_fx(end_fx_x) as f64 * scaling_factor;
                    let ey = from_fx(end_fx_y) as f64 * scaling_factor;
                    let s = chart.slider(o);
                    let total_path_px = (s.length as f64 / FX_ONE as f64) * (s.spans as f64);
                    let lazy_travel_px = (total_path_px - follow_radius_px * 0.5).max(0.0);
                    let travel_time = (((o.end - o.t).max(0) as f64 / 1000.0) / rate).max(MIN_DELTA_MS);
                    (ex, ey, lazy_travel_px * scaling_factor, travel_time)
                }
                ObjectKind::Circle | ObjectKind::Spinner => (sx, sy, 0.0, MIN_DELTA_MS),
            };
            geoms.push(ObjGeom {
                start_ms,
                start_x: sx,
                start_y: sy,
                end_x: ex,
                end_y: ey,
                is_spinner: o.kind == ObjectKind::Spinner,
                travel_dist_norm,
                travel_time_ms,
            });
        }

        let mut aim_skill = SkillTracker::new(AIM_DECAY_BASE);
        let mut aim_no_sliders_skill = SkillTracker::new(AIM_DECAY_BASE);
        let mut speed_skill = SkillTracker::new(SPEED_DECAY_BASE);
        let mut fl_skill = SkillTracker::new(FL_DECAY_BASE);

        let mut strain_peaks: Vec<f32> = Vec::new();
        let mut speed_strains: Vec<f64> = Vec::with_capacity(geoms.len());

        let mut current_section_end =
            ((geoms[0].start_ms / SECTION_LEN_MS).floor() + 1.0) * SECTION_LEN_MS;
        let mut prev_delta_ms = 0.0_f64;

        for i in 1..geoms.len() {
            let prev = &geoms[i - 1];
            let curr = &geoms[i];

            // Advance 400 ms sections when crossing section boundaries.
            if curr.start_ms > current_section_end {
                // Guard against extreme synthetic gaps (e.g. > 1 hour).
                let gap = curr.start_ms - current_section_end;
                if gap > 3_600_000.0 {
                    let combined =
                        (aim_skill.current_section_peak + speed_skill.current_section_peak) as f32;
                    strain_peaks.push(if combined.is_finite() { combined.max(0.0) } else { 0.0 });
                    aim_skill.save_peak_and_start_section(current_section_end, prev.start_ms);
                    aim_no_sliders_skill
                        .save_peak_and_start_section(current_section_end, prev.start_ms);
                    speed_skill.save_peak_and_start_section(current_section_end, prev.start_ms);
                    if has_fl {
                        fl_skill.save_peak_and_start_section(current_section_end, prev.start_ms);
                    }
                    current_section_end =
                        ((curr.start_ms / SECTION_LEN_MS).floor() + 1.0) * SECTION_LEN_MS;
                } else {
                    while curr.start_ms > current_section_end {
                        let combined = (aim_skill.current_section_peak
                            + speed_skill.current_section_peak)
                            as f32;
                        strain_peaks
                            .push(if combined.is_finite() { combined.max(0.0) } else { 0.0 });
                        aim_skill.save_peak_and_start_section(current_section_end, prev.start_ms);
                        aim_no_sliders_skill
                            .save_peak_and_start_section(current_section_end, prev.start_ms);
                        speed_skill.save_peak_and_start_section(current_section_end, prev.start_ms);
                        if has_fl {
                            fl_skill.save_peak_and_start_section(current_section_end, prev.start_ms);
                        }
                        current_section_end += SECTION_LEN_MS;
                    }
                }
            }

            let raw_delta_ms = (curr.start_ms - prev.start_ms).max(0.0);
            let strain_time = raw_delta_ms.max(MIN_DELTA_MS);
            let delta_s = raw_delta_ms / 1000.0;

            if curr.is_spinner || prev.is_spinner {
                aim_skill.push_strain(delta_s, 0.0);
                aim_no_sliders_skill.push_strain(delta_s, 0.0);
                let s = speed_skill.push_strain(delta_s, 0.0);
                speed_strains.push(s);
                if has_fl {
                    fl_skill.push_strain(delta_s, 0.0);
                }
                prev_delta_ms = strain_time;
                continue;
            }

            // Jump distance from previous object's end position to current object's start.
            let dx = curr.start_x - prev.end_x;
            let dy = curr.start_y - prev.end_y;
            let jump_dist = dx.hypot(dy);

            // Angle at `prev` formed by `(prev2 -> prev)` and `(prev -> curr)`.
            let angle = if i >= 2 && !geoms[i - 2].is_spinner {
                let prev2 = &geoms[i - 2];
                let v1x = prev2.start_x - prev.start_x;
                let v1y = prev2.start_y - prev.start_y;
                let v2x = curr.start_x - prev.start_x;
                let v2y = curr.start_y - prev.start_y;
                let len1 = v1x.hypot(v1y);
                let len2 = v2x.hypot(v2y);
                if len1 > 1e-4 && len2 > 1e-4 {
                    let cos_a = ((v1x * v2x + v1y * v2y) / (len1 * len2)).clamp(-1.0, 1.0);
                    Some(cos_a.acos())
                } else {
                    None
                }
            } else {
                None
            };

            // --- Aim Skill ---
            let jump_vel = jump_dist / strain_time;
            let mut wide_angle_bonus = 0.0;
            let mut acute_angle_bonus = 0.0;
            if let Some(a) = angle {
                let wide_x = (a.clamp(PI / 6.0, 5.0 * PI / 6.0) - PI / 6.0) * 0.75;
                wide_angle_bonus = wide_x.sin().powi(2) * 0.35;
                if a < PI / 3.0 {
                    let acute_x = (a / (PI / 3.0) * (PI / 2.0)).cos();
                    let speed_gate = (1.0 - ((strain_time - 100.0).max(0.0) / 300.0)).clamp(0.0, 1.0);
                    acute_angle_bonus = acute_x.powi(2) * 0.25 * speed_gate;
                }
            }
            let aim_no_slider_eval = jump_vel * (1.0 + wide_angle_bonus + acute_angle_bonus);
            let slider_travel_vel = if prev.travel_dist_norm > 0.0 {
                (prev.travel_dist_norm / prev.travel_time_ms) * 0.5
            } else {
                0.0
            };
            let aim_eval = aim_no_slider_eval + slider_travel_vel;

            aim_skill.push_strain(delta_s, aim_eval * AIM_SKILL_MULTIPLIER);
            aim_no_sliders_skill.push_strain(delta_s, aim_no_slider_eval * AIM_SKILL_MULTIPLIER);

            // --- Speed Skill ---
            let speed_dist = (jump_dist + prev.travel_dist_norm * 0.5).min(SINGLE_SPACING_THRESHOLD);
            let distance_bonus = 1.0 + 0.5 * (speed_dist / SINGLE_SPACING_THRESHOLD).powi(2);

            let speed_bonus = if strain_time < MIN_SPEED_BONUS_MS {
                1.0 + 0.75 * ((MIN_SPEED_BONUS_MS - strain_time) / 40.0).powi(2)
            } else {
                1.0
            };

            let rhythm_mult = if prev_delta_ms > 0.0 && strain_time <= 400.0 && prev_delta_ms <= 400.0
            {
                let ratio = (strain_time / prev_delta_ms).max(prev_delta_ms / strain_time);
                if ratio > 1.2 && ratio < 8.0 {
                    let frac = (ratio - ratio.round()).abs();
                    let transition = ((ratio - 1.0).min(2.0) / 2.0) * (0.5 + frac);
                    1.0 + 0.35 * transition.min(1.0)
                } else {
                    1.0
                }
            } else {
                1.0
            };

            let speed_eval = (speed_bonus * distance_bonus / strain_time) * rhythm_mult;
            let s = speed_skill.push_strain(delta_s, speed_eval * SPEED_SKILL_MULTIPLIER);
            speed_strains.push(s);

            // --- Flashlight Skill ---
            if has_fl {
                // FL circle shrinks at 100 and 200 combo, increasing memorization/reading demand.
                let combo_density = 1.0 + ((i as f64) / 200.0).min(1.0) * 0.5;
                let fl_dist = jump_dist + prev.travel_dist_norm * 0.35;
                let fl_eval = (fl_dist / strain_time.max(50.0)) * combo_density * fl_preempt_factor;
                fl_skill.push_strain(delta_s, fl_eval * FL_SKILL_MULTIPLIER);
            }

            prev_delta_ms = strain_time;
        }

        // Flush final section peaks.
        let final_combined =
            (aim_skill.current_section_peak + speed_skill.current_section_peak) as f32;
        strain_peaks.push(if final_combined.is_finite() { final_combined.max(0.0) } else { 0.0 });
        aim_skill.finish_peak();
        aim_no_sliders_skill.finish_peak();
        speed_skill.finish_peak();
        if has_fl {
            fl_skill.finish_peak();
        }

        let aim = sanitize_non_neg(aim_skill.difficulty_value().sqrt() * DIFFICULTY_MULTIPLIER);
        let aim_no_sliders =
            sanitize_non_neg(aim_no_sliders_skill.difficulty_value().sqrt() * DIFFICULTY_MULTIPLIER);
        let speed = sanitize_non_neg(speed_skill.difficulty_value().sqrt() * DIFFICULTY_MULTIPLIER);
        let flashlight = if has_fl {
            sanitize_non_neg(fl_skill.difficulty_value().sqrt() * DIFFICULTY_MULTIPLIER)
        } else {
            0.0
        };

        let slider_factor = if aim > 0.0 {
            (aim_no_sliders / aim).clamp(0.5, 1.0)
        } else {
            1.0
        };

        // Relevant speed note count via osu!'s sigmoid weighting.
        let max_speed_strain = speed_strains.iter().copied().fold(0.0_f64, f64::max);
        let speed_note_count = if max_speed_strain > 0.0 {
            sanitize_non_neg(
                speed_strains
                    .iter()
                    .map(|&s| 1.0 / (1.0 + (-((s / max_speed_strain * 12.0) - 6.0)).exp()))
                    .sum(),
            )
        } else {
            0.0
        };

        // Combined Star Rating using osu!'s Minkowski-style norm.
        let stars = sanitize_non_neg(
            (aim.powf(1.1) + speed.powf(1.1) + flashlight.powf(1.1)).powf(1.0 / 1.1)
                * STAR_RATING_BASE_SCALE,
        );

        Self {
            stars,
            aim,
            speed,
            flashlight,
            slider_factor,
            speed_note_count,
            max_combo,
            n_circles,
            n_sliders,
            n_spinners,
            strain_peaks,
        }
    }

    /// Resample `strain_peaks` into `count` normalized buckets in `0.0..=1.0`
    /// for rendering a Strain Graph.
    pub fn strain_buckets(&self, count: usize) -> Vec<f32> {
        if count == 0 || self.strain_peaks.is_empty() {
            return Vec::new();
        }
        let max_peak = self.strain_peaks.iter().copied().fold(0.0f32, f32::max);
        if max_peak <= 0.0 {
            return vec![0.0; count];
        }
        let n = self.strain_peaks.len();
        (0..count)
            .map(|i| {
                let lo = i * n / count;
                let hi = ((i + 1) * n / count).max(lo + 1).min(n);
                let peak = self.strain_peaks[lo..hi].iter().copied().fold(0.0f32, f32::max);
                (peak / max_peak).clamp(0.0, 1.0)
            })
            .collect()
    }
}

impl Performance {
    pub fn compute(
        attrs: &DifficultyAttributes,
        chart: &Chart,
        summary: Summary,
        game_mods: u32,
        rate: f64,
    ) -> Self {
        let total_hits = summary.n300 + summary.n100 + summary.n50 + summary.miss;
        if total_hits == 0 || chart.objects.is_empty() {
            return Self::default();
        }

        let rate = effective_rate(game_mods, rate);
        let total_hits_f = total_hits as f64;
        let accuracy = ((300.0 * summary.n300 as f64
            + 100.0 * summary.n100 as f64
            + 50.0 * summary.n50 as f64)
            / (300.0 * total_hits_f))
            .clamp(0.0, 1.0);

        // Effective AR from rate-adjusted preempt time.
        let preempt_ms = (chart.preempt as f64 / 1000.0) / rate;
        let effective_ar = if preempt_ms > 1200.0 {
            (1800.0 - preempt_ms) / 120.0
        } else {
            (1200.0 - preempt_ms) / 150.0 + 5.0
        }
        .clamp(-10.0, 13.0);

        // Effective OD from rate-adjusted 300 hit window.
        let window_300_ms = ((chart.window_300 as f64 + 500.0) / 1000.0) / rate;
        let effective_od = ((80.0 - window_300_ms) / 6.0).clamp(-10.0, 13.33);
        let clamped_od = effective_od.max(0.0);

        // Effective miss count (accounts for sliderbreaks via combo deficit).
        let misses = summary.miss as f64;
        let mut effective_miss_count = misses;
        if attrs.n_sliders > 0 && attrs.max_combo > 0 {
            let full_combo_threshold = attrs.max_combo as f64 - 0.1 * attrs.n_sliders as f64;
            if (summary.max_combo as f64) < full_combo_threshold && full_combo_threshold > 0.0 {
                let combo_based = full_combo_threshold / (summary.max_combo.max(1) as f64);
                let upper = summary.n100 as f64 + summary.n50 as f64 + misses;
                effective_miss_count = effective_miss_count.max(combo_based.min(upper));
            }
        }
        let effective_miss_count = effective_miss_count.clamp(misses, total_hits_f);

        let length_bonus = 0.95
            + 0.4 * (total_hits_f / 2000.0).min(1.0)
            + if total_hits_f > 2000.0 {
                (total_hits_f / 2000.0).log10() * 0.5
            } else {
                0.0
            };

        let combo_scale = if attrs.max_combo > 0 {
            ((summary.max_combo as f64).powf(0.8) / (attrs.max_combo as f64).powf(0.8)).min(1.0)
        } else {
            1.0
        };

        let hd_bonus = if game_mods & mods::HIDDEN != 0 {
            1.0 + 0.04 * (12.0 - effective_ar).clamp(0.0, 12.0)
        } else {
            1.0
        };

        // --- Aim PP ---
        let aim_pp = if attrs.aim > 0.0 {
            let mut val = (5.0 * (attrs.aim / DIFFICULTY_MULTIPLIER).max(1.0) - 4.0).powi(3)
                / 100_000.0;
            val *= length_bonus;
            if effective_miss_count > 0.0 {
                val *= 0.97
                    * (1.0 - (effective_miss_count / total_hits_f).powf(0.775))
                        .powf(effective_miss_count);
            }
            val *= combo_scale;

            let mut ar_factor = 0.0;
            if effective_ar > 10.33 {
                ar_factor = 0.3 * (effective_ar - 10.33);
            } else if effective_ar < 8.0 {
                ar_factor = 0.05 * (8.0 - effective_ar).min(8.0);
            }
            val *= 1.0 + ar_factor * length_bonus;
            val *= hd_bonus;
            val *= 0.5 + accuracy / 2.0;
            val *= 0.98 + clamped_od.powi(2) / 2500.0;
            sanitize_non_neg(val)
        } else {
            0.0
        };

        // --- Speed PP ---
        let speed_pp = if attrs.speed > 0.0 {
            let mut val = (5.0 * (attrs.speed / DIFFICULTY_MULTIPLIER).max(1.0) - 4.0).powi(3)
                / 100_000.0;
            val *= length_bonus;
            if effective_miss_count > 0.0 {
                let denom = ((attrs.speed_note_count + total_hits_f) * 0.5).max(1.0);
                val *= 0.97
                    * (1.0 - (effective_miss_count / denom).min(1.0).powf(0.775))
                        .powf(effective_miss_count.powf(0.875));
            }
            if effective_ar > 10.33 {
                let ar_factor = 0.3 * (effective_ar - 10.33);
                val *= 1.0 + ar_factor * length_bonus;
            }
            val *= hd_bonus;
            val *= (0.95 + clamped_od.powi(2) / 750.0)
                * accuracy.powf((14.5 - effective_od.max(8.0)) / 2.0);
            let n50 = summary.n50 as f64;
            let n50_threshold = total_hits_f / 500.0;
            if n50 > n50_threshold {
                val *= 0.99_f64.powf(n50 - n50_threshold);
            }
            sanitize_non_neg(val)
        } else {
            0.0
        };

        // --- Accuracy PP ---
        let n_circles = attrs.n_circles as f64;
        let acc_pp = if n_circles > 0.0 {
            let effective_circles = n_circles.min(total_hits_f).max(1.0);
            let non_circles = (total_hits_f - effective_circles).max(0.0);
            let better_acc = (((summary.n300 as f64 - non_circles) * 6.0
                + summary.n100 as f64 * 2.0
                + summary.n50 as f64)
                / (effective_circles * 6.0))
                .clamp(0.0, 1.0);
            let mut val = 1.52163_f64.powf(clamped_od) * better_acc.powi(24) * 2.83;
            val *= (effective_circles / 1000.0).powf(0.3).min(1.15);
            if game_mods & mods::HIDDEN != 0 {
                val *= 1.08;
            }
            if game_mods & mods::FLASHLIGHT != 0 {
                val *= 1.02;
            }
            sanitize_non_neg(val)
        } else {
            0.0
        };

        // --- Flashlight PP ---
        let fl_pp = if game_mods & mods::FLASHLIGHT != 0 && attrs.flashlight > 0.0 {
            let mut val = attrs.flashlight.powi(2) * 25.0;
            if effective_miss_count > 0.0 {
                val *= 0.97
                    * (1.0 - (effective_miss_count / total_hits_f).powf(0.775))
                        .powf(effective_miss_count.powf(0.875));
            }
            val *= combo_scale;
            let fl_length_bonus = 0.7
                + 0.1 * (total_hits_f / 200.0).min(1.0)
                + if total_hits_f > 200.0 {
                    0.2 * ((total_hits_f - 200.0) / 200.0).min(1.0)
                } else {
                    0.0
                };
            val *= fl_length_bonus;
            val *= 0.5 + accuracy / 2.0;
            val *= 0.98 + clamped_od.powi(2) / 2500.0;
            sanitize_non_neg(val)
        } else {
            0.0
        };

        // --- Total PP ---
        let mut multiplier = 1.14_f64;
        if game_mods & mods::NO_FAIL != 0 {
            multiplier *= (0.90 - 0.02 * effective_miss_count).max(0.75);
        }
        if game_mods & mods::SPUN_OUT != 0 {
            let spinner_ratio = (attrs.n_spinners as f64 / total_hits_f).clamp(0.0, 1.0);
            multiplier *= (0.95 - 0.05 * spinner_ratio.powf(0.85)).max(0.75);
        }

        let pp = sanitize_non_neg(
            (aim_pp.powf(1.1) + speed_pp.powf(1.1) + acc_pp.powf(1.1) + fl_pp.powf(1.1))
                .powf(1.0 / 1.1)
                * multiplier,
        );

        Self { pp, aim_pp, speed_pp, acc_pp, fl_pp }
    }

    /// Compute live PP for an in-progress run without heap allocations.
    #[allow(clippy::too_many_arguments)]
    pub fn compute_live(
        attrs: &DifficultyAttributes,
        chart: &Chart,
        max_combo: u32,
        n300: u32,
        n100: u32,
        n50: u32,
        misses: u32,
        game_mods: u32,
        rate: f64,
    ) -> Self {
        let summary = Summary {
            score: 0,
            max_combo,
            n300,
            n100,
            n50,
            miss: misses,
            state_hash: 0,
        };
        Self::compute(attrs, chart, summary, game_mods, rate)
    }

    /// Estimate SS PP for a chart from its difficulty attributes.
    pub fn perfect(attrs: &DifficultyAttributes, chart: &Chart, game_mods: u32, rate: f64) -> Self {
        let total = chart.objects.len() as u32;
        Self::compute_live(attrs, chart, attrs.max_combo, total, 0, 0, 0, game_mods, rate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::{ChartBuilder, Difficulty, NestedKind};
    use crate::{to_fx, Fx, MS};

    fn px(x: f32, y: f32) -> (Fx, Fx) {
        (to_fx(x), to_fx(y))
    }

    fn build_jump_chart(d: Difficulty, count: usize, step_ms: i64, spacing: f32) -> Chart {
        let mut b = ChartBuilder::new(d);
        let half = (spacing * 0.5).min(240.0);
        for i in 0..count {
            let x = if i % 2 == 0 { 256.0 - half } else { 256.0 + half };
            let y = if (i / 2) % 2 == 0 { 120.0 } else { 260.0 };
            b.circle(i as i64 * step_ms * MS, to_fx(x), to_fx(y));
        }
        b.build()
    }

    fn build_stream_chart(d: Difficulty, count: usize, step_ms: i64) -> Chart {
        let mut b = ChartBuilder::new(d);
        for i in 0..count {
            let angle = i as f32 * 0.35;
            let x = 256.0 + angle.cos() * 80.0;
            let y = 192.0 + angle.sin() * 80.0;
            b.circle(i as i64 * step_ms * MS, to_fx(x), to_fx(y));
        }
        b.build()
    }

    fn assert_finite_non_neg_attrs(a: &DifficultyAttributes) {
        assert!(a.stars.is_finite() && a.stars >= 0.0, "stars={}", a.stars);
        assert!(a.aim.is_finite() && a.aim >= 0.0, "aim={}", a.aim);
        assert!(a.speed.is_finite() && a.speed >= 0.0, "speed={}", a.speed);
        assert!(a.flashlight.is_finite() && a.flashlight >= 0.0, "fl={}", a.flashlight);
        assert!(
            a.slider_factor.is_finite() && a.slider_factor >= 0.0,
            "slider_factor={}",
            a.slider_factor
        );
        assert!(
            a.speed_note_count.is_finite() && a.speed_note_count >= 0.0,
            "speed_note_count={}",
            a.speed_note_count
        );
    }

    fn assert_finite_non_neg_pp(p: &Performance) {
        assert!(p.pp.is_finite() && p.pp >= 0.0, "pp={}", p.pp);
        assert!(p.aim_pp.is_finite() && p.aim_pp >= 0.0, "aim_pp={}", p.aim_pp);
        assert!(p.speed_pp.is_finite() && p.speed_pp >= 0.0, "speed_pp={}", p.speed_pp);
        assert!(p.acc_pp.is_finite() && p.acc_pp >= 0.0, "acc_pp={}", p.acc_pp);
        assert!(p.fl_pp.is_finite() && p.fl_pp >= 0.0, "fl_pp={}", p.fl_pp);
    }

    #[test]
    fn empty_and_single_object_charts_are_safe() {
        let d = Difficulty { cs: 4.0, od: 8.0, ar: 9.0, hp: 5.0 };

        let empty = ChartBuilder::new(d).build();
        let attrs = DifficultyAttributes::compute(&empty, 0, 1.0);
        assert_finite_non_neg_attrs(&attrs);
        assert_eq!(attrs.stars, 0.0);
        assert_eq!(attrs.max_combo, 0);
        assert!(attrs.strain_buckets(16).is_empty());
        let pp = Performance::perfect(&attrs, &empty, 0, 1.0);
        assert_finite_non_neg_pp(&pp);
        assert_eq!(pp.pp, 0.0);

        let mut single_b = ChartBuilder::new(d);
        single_b.circle(1000 * MS, to_fx(256.0), to_fx(192.0));
        let single = single_b.build();
        let attrs = DifficultyAttributes::compute(&single, 0, 1.0);
        assert_finite_non_neg_attrs(&attrs);
        assert_eq!(attrs.stars, 0.0);
        assert_eq!(attrs.n_circles, 1);
        assert_eq!(attrs.max_combo, 1);
        let pp = Performance::perfect(&attrs, &single, 0, 1.0);
        assert_finite_non_neg_pp(&pp);
    }

    #[test]
    fn extreme_overrides_and_rates_stay_finite() {
        let extreme_d = Difficulty { cs: 12.1, od: -10.0, ar: -10.0, hp: 10.0 };
        let chart = build_jump_chart(extreme_d, 60, 150, 220.0);

        for &rate in &[0.05, 0.5, 1.0, 2.5, f64::NAN, -1.0, f64::INFINITY] {
            let attrs = DifficultyAttributes::compute(&chart, mods::FLASHLIGHT | mods::HIDDEN, rate);
            assert_finite_non_neg_attrs(&attrs);
            let pp = Performance::perfect(&attrs, &chart, mods::FLASHLIGHT | mods::HIDDEN, rate);
            assert_finite_non_neg_pp(&pp);
        }

        let high_d = Difficulty { cs: 15.0, od: 13.0, ar: 13.0, hp: 10.0 };
        let high_chart = build_jump_chart(high_d, 60, 100, 260.0);
        let attrs = DifficultyAttributes::compute(&high_chart, mods::DOUBLE_TIME, 2.5);
        assert_finite_non_neg_attrs(&attrs);
        let pp = Performance::perfect(&attrs, &high_chart, mods::DOUBLE_TIME, 2.5);
        assert_finite_non_neg_pp(&pp);
    }

    #[test]
    fn fast_jumps_and_streams_rate_higher_than_slow_simple() {
        let d = Difficulty { cs: 4.0, od: 8.0, ar: 9.0, hp: 5.0 };
        let slow = build_jump_chart(d, 100, 450, 90.0);
        let fast_jumps = build_jump_chart(d, 150, 150, 280.0);
        let fast_streams = build_stream_chart(d, 200, 70);

        let a_slow = DifficultyAttributes::compute(&slow, 0, 1.0);
        let a_jumps = DifficultyAttributes::compute(&fast_jumps, 0, 1.0);
        let a_streams = DifficultyAttributes::compute(&fast_streams, 0, 1.0);

        assert!(
            a_jumps.stars > a_slow.stars + 2.0,
            "fast jumps ({:.2}*) should be much harder than slow ({:.2}*)",
            a_jumps.stars,
            a_slow.stars
        );
        assert!(
            a_streams.stars > a_slow.stars + 2.0,
            "fast streams ({:.2}*) should be much harder than slow ({:.2}*)",
            a_streams.stars,
            a_slow.stars
        );
        assert!(
            a_streams.speed > a_slow.speed,
            "fast streams speed ({:.2}) should exceed slow ({:.2})",
            a_streams.speed,
            a_slow.speed
        );
        assert!(
            a_jumps.aim > a_slow.aim,
            "fast jumps aim ({:.2}) should exceed slow ({:.2})",
            a_jumps.aim,
            a_slow.aim
        );
    }

    #[test]
    fn dt_gt_nm_gt_ht_stars_and_pp() {
        let d = Difficulty { cs: 4.0, od: 8.0, ar: 9.0, hp: 5.0 };
        let chart = build_jump_chart(d, 160, 175, 220.0);

        let a_ht = DifficultyAttributes::compute(&chart, mods::HALF_TIME, 0.75);
        let a_nm = DifficultyAttributes::compute(&chart, 0, 1.0);
        let a_dt = DifficultyAttributes::compute(&chart, mods::DOUBLE_TIME, 1.5);

        assert!(
            a_dt.stars > a_nm.stars && a_nm.stars > a_ht.stars,
            "expected DT ({:.2}*) > NM ({:.2}*) > HT ({:.2}*)",
            a_dt.stars,
            a_nm.stars,
            a_ht.stars
        );

        let pp_ht = Performance::perfect(&a_ht, &chart, mods::HALF_TIME, 0.75);
        let pp_nm = Performance::perfect(&a_nm, &chart, 0, 1.0);
        let pp_dt = Performance::perfect(&a_dt, &chart, mods::DOUBLE_TIME, 1.5);

        assert!(
            pp_dt.pp > pp_nm.pp && pp_nm.pp > pp_ht.pp,
            "expected DT ({:.1}pp) > NM ({:.1}pp) > HT ({:.1}pp)",
            pp_dt.pp,
            pp_nm.pp,
            pp_ht.pp
        );
    }

    #[test]
    fn hr_gt_nm_gt_ez_stars() {
        let base = Difficulty { cs: 4.0, od: 8.0, ar: 9.0, hp: 5.0 };
        let c_ez = build_jump_chart(mods::difficulty(base, mods::EASY), 140, 170, 220.0);
        let c_nm = build_jump_chart(base, 140, 170, 220.0);
        let c_hr = build_jump_chart(mods::difficulty(base, mods::HARD_ROCK), 140, 170, 220.0);

        let a_ez = DifficultyAttributes::compute(&c_ez, mods::EASY, 1.0);
        let a_nm = DifficultyAttributes::compute(&c_nm, 0, 1.0);
        let a_hr = DifficultyAttributes::compute(&c_hr, mods::HARD_ROCK, 1.0);

        assert!(
            a_hr.stars > a_nm.stars && a_nm.stars > a_ez.stars,
            "expected HR ({:.2}*) > NM ({:.2}*) > EZ ({:.2}*)",
            a_hr.stars,
            a_nm.stars,
            a_ez.stars
        );
    }

    #[test]
    fn pp_ordering_acc_miss_hd_fl_and_relax() {
        let d = Difficulty { cs: 4.0, od: 8.5, ar: 9.2, hp: 5.0 };
        let chart = build_jump_chart(d, 200, 165, 220.0);
        let n = chart.objects.len() as u32;

        let attrs_nm = DifficultyAttributes::compute(&chart, 0, 1.0);
        let attrs_hd = DifficultyAttributes::compute(&chart, mods::HIDDEN, 1.0);
        let attrs_fl = DifficultyAttributes::compute(&chart, mods::FLASHLIGHT, 1.0);

        let pp_ss = Performance::perfect(&attrs_nm, &chart, 0, 1.0);
        let pp_95 = Performance::compute_live(&attrs_nm, &chart, n, n - 15, 15, 0, 0, 0, 1.0);
        let pp_miss = Performance::compute_live(&attrs_nm, &chart, n / 2, n - 15, 10, 0, 5, 0, 1.0);

        assert!(
            pp_ss.pp > pp_95.pp && pp_95.pp > pp_miss.pp,
            "expected SS ({:.1}) > 95% ({:.1}) > miss ({:.1})",
            pp_ss.pp,
            pp_95.pp,
            pp_miss.pp
        );

        let pp_hd = Performance::perfect(&attrs_hd, &chart, mods::HIDDEN, 1.0);
        let pp_fl = Performance::perfect(&attrs_fl, &chart, mods::FLASHLIGHT, 1.0);
        assert!(
            pp_hd.pp > pp_ss.pp,
            "HD ({:.1}) should increase PP over NM ({:.1})",
            pp_hd.pp,
            pp_ss.pp
        );
        assert!(
            pp_fl.pp > pp_ss.pp && pp_fl.fl_pp > 0.0,
            "FL ({:.1}, fl_pp={:.1}) should increase PP over NM ({:.1})",
            pp_fl.pp,
            pp_fl.fl_pp,
            pp_ss.pp
        );

        // Relax / Autopilot still compute PP cleanly (McOsu behavior).
        let pp_rx = Performance::perfect(&attrs_nm, &chart, mods::RELAX, 1.0);
        let pp_ap = Performance::perfect(&attrs_nm, &chart, mods::AUTOPILOT, 1.0);
        assert!((pp_rx.pp - pp_ss.pp).abs() < 1e-6);
        assert!((pp_ap.pp - pp_ss.pp).abs() < 1e-6);

        // NoFail reduces PP.
        let pp_nf = Performance::perfect(&attrs_nm, &chart, mods::NO_FAIL, 1.0);
        assert!(pp_nf.pp < pp_ss.pp);
    }

    #[test]
    fn strain_buckets_normalized_and_higher_in_dense_sections() {
        let d = Difficulty { cs: 4.0, od: 8.0, ar: 9.0, hp: 5.0 };
        let mut b = ChartBuilder::new(d);
        // First half: slow sparse circles (0..8s, every 800 ms, tiny spacing).
        for i in 0..10 {
            b.circle(i * 800 * MS, to_fx(240.0 + (i % 2) as f32 * 20.0), to_fx(192.0));
        }
        // Second half: dense fast cross-screen jumps (8.5..16.5s, every 150 ms, 300 px jumps).
        for i in 0..54 {
            let x = if i % 2 == 0 { 100.0 } else { 400.0 };
            let y = if (i / 2) % 2 == 0 { 100.0 } else { 280.0 };
            b.circle((8500 + i * 150) * MS, to_fx(x), to_fx(y));
        }
        let chart = b.build();
        let attrs = DifficultyAttributes::compute(&chart, 0, 1.0);
        let buckets = attrs.strain_buckets(20);
        assert_eq!(buckets.len(), 20);
        for &v in &buckets {
            assert!((0.0..=1.0).contains(&v), "bucket out of 0..=1 range: {v}");
        }
        let first_half_avg: f32 = buckets[..8].iter().sum::<f32>() / 8.0;
        let second_half_avg: f32 = buckets[12..].iter().sum::<f32>() / 8.0;
        assert!(
            second_half_avg > first_half_avg * 2.0,
            "dense second half ({second_half_avg:.3}) should have much higher strain than sparse first half ({first_half_avg:.3})"
        );
    }

    #[test]
    fn counts_sliders_and_spinners_correctly() {
        let d = Difficulty { cs: 4.0, od: 8.0, ar: 9.0, hp: 5.0 };
        let mut b = ChartBuilder::new(d);
        b.circle(1000 * MS, to_fx(100.0), to_fx(100.0));
        b.slider(
            1500 * MS,
            &[px(200.0, 100.0), px(350.0, 100.0)],
            2,
            500 * MS,
            &[
                (1750 * MS, NestedKind::Tick),
                (2000 * MS, NestedKind::Repeat),
                (2250 * MS, NestedKind::Tick),
                (2500 * MS, NestedKind::Tail),
            ],
        );
        b.spinner(3000 * MS, 4500 * MS);
        let chart = b.build();
        let attrs = DifficultyAttributes::compute(&chart, 0, 1.0);
        assert_eq!(attrs.n_circles, 1);
        assert_eq!(attrs.n_sliders, 1);
        assert_eq!(attrs.n_spinners, 1);
        // 1 circle + (1 head + 4 nested) + 1 spinner = 7
        assert_eq!(attrs.max_combo, 7);
        assert_finite_non_neg_attrs(&attrs);
    }
}
