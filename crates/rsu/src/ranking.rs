//! The result screen, laid out as McOsu's (`OsuRankingScreen`): the map
//! and the player across the top, the panel of counts below it on the
//! left, the grade on the right.

use crate::browser::draw_back;
use crate::session::Outcome;
use crate::skin::{Skin, Sprite, MOD_IMAGES};
use crate::text::StackStr;
use crate::ui::{self, Backdrop, Input, Metrics, Rect};
use std::fmt::Write;
use rsu_core::game::{HitResult, Input as GameInput, Summary};
use rsu_core::{mods, Time};
use rsu_formats::osr::Frame;
use rsu_gfx::Batch;

const KEY_W: u32 = 17;
const KEY_R: u32 = 19;

/// The letter grade, by osu!'s rules: the share of 300s decides, misses
/// and 50s cap it.
pub fn rank(s: &Summary) -> &'static str {
    let total = s.n300 + s.n100 + s.n50 + s.miss;
    if total == 0 {
        return "-";
    }
    let share = |n: u32| n as f64 / total as f64;
    let (r300, r50, clean) = (share(s.n300), share(s.n50), s.miss == 0);
    if s.n300 == total {
        "SS"
    } else if r300 > 0.9 && r50 <= 0.01 && clean {
        "S"
    } else if (r300 > 0.8 && clean) || r300 > 0.9 {
        "A"
    } else if (r300 > 0.7 && clean) || r300 > 0.8 {
        "B"
    } else if r300 > 0.6 {
        "C"
    } else {
        "D"
    }
}

/// The grade with the mods: hidden turns SS and S silver ("SSH", "SH").
pub fn graded(s: &Summary, game_mods: u32) -> &'static str {
    match rank(s) {
        "SS" if game_mods & mods::HIDDEN != 0 => "SSH",
        "S" if game_mods & mods::HIDDEN != 0 => "SH",
        g => g,
    }
}

/// The letters a grade is written with ("SSH" is a silver "SS").
pub fn grade_letters(grade: &str) -> &str {
    grade.strip_suffix('H').unwrap_or(grade)
}

/// Where a grade's images are in `skin::Menu::grades`.
pub fn grade_index(grade: &str) -> usize {
    crate::skin::GRADES.iter().position(|g| *g == grade).unwrap_or(5)
}

pub fn grade_colour(grade: &str) -> [u8; 4] {
    match grade {
        "SS" | "S" => [255, 215, 90, 255],
        "SSH" | "SH" => [215, 220, 235, 255],
        "A" => [120, 230, 150, 255],
        "B" => [120, 190, 255, 255],
        "C" => [200, 140, 255, 255],
        _ => [255, 110, 110, 255],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultsAction {
    None,
    Back,
    Retry,
    Watch,
}

pub struct Results {
    pub outcome: Outcome,
    /// "Artist - Title [Difficulty]".
    pub title: String,
    pub creator: String,
    pub player: String,
    /// "2026-11-15 12:34", local time; made when the screen is.
    pub played: String,
    pub mods: u32,
    /// Effective map rate, independent of the displayed mod icons.
    pub map_speed: f64,
    /// The play itself, for watching it again.
    pub recorded: Vec<GameInput>,
    /// Whether this result has a compatible recording in memory.
    pub watch_available: bool,
    /// Retry explicitly drops unsupported stable modifiers.
    pub retry_drops_mods: bool,
    /// Original stable frames for the viewer, never used for judgement.
    pub stable_frames: Option<Vec<Frame>>,
    pub end_time: Time,
    pub shown: f32,
    pub back_hover: f32,
}

/// A moment as local date and time.
pub fn date_time(unix_time: i64) -> String {
    let t = unix_time as libc::time_t;
    // SAFETY: both pointers are to live values of the right types;
    // localtime_r writes only into `tm`.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        #[cfg(unix)]
        libc::localtime_r(&t, &mut tm);
        #[cfg(windows)]
        libc::localtime_s(&mut tm, &t);
        tm
    };
    format!("{:04}-{:02}-{:02} {:02}:{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min)
}

/// Draw a McOsu-style hit-error scatter graph inside `area`.
///
/// Emits nothing when `samples` is empty or `area` is degenerate.
#[allow(clippy::too_many_arguments, dead_code)]
pub fn draw_hit_error_graph(
    batch: &mut Batch,
    area: Rect,
    samples: &[crate::play::HitSample],
    window_300_ms: f32,
    window_100_ms: f32,
    window_50_ms: f32,
    mean_ms: f64,
    ur: f64,
    m: &Metrics,
) {
    if samples.is_empty() || area.w <= 0.0 || area.h <= 0.0 {
        return;
    }

    let radius = m.px(8.0).clamp(4.0, 12.0);
    // Dark translucent card with subtle border.
    batch.rrect(area.x, area.y, area.w, area.h, radius, [14, 16, 22, 195]);
    batch.frame(area.x, area.y, area.w, area.h, radius, m.px(1.5).max(1.0), [255, 255, 255, 45]);

    let pad = m.px(10.0).max(6.0);
    let header_px = m.px(15.0).clamp(10.0, 22.0);
    let header_y = area.y + pad;
    ui::text(batch, area.x + pad, header_y, header_px, [220, 225, 235, 230], "Hit Error");

    let mut header = StackStr::<64>::new();
    if mean_ms.is_finite() {
        let _ = write!(header, "Mean: {:+.1}ms", mean_ms);
    } else {
        let _ = write!(header, "Mean: --");
    }
    if ur.is_finite() && ur >= 0.0 {
        let _ = write!(header, "  UR: {:.1}", ur);
    } else {
        let _ = write!(header, "  UR: --");
    }
    ui::right_aligned(batch, area.x + area.w - pad, header_y, header_px, [215, 222, 235, 225], header.as_str());

    let axis_px = m.px(12.0).clamp(8.5, 16.0);
    let axis_gap = m.px(6.0).max(4.0);
    let axis_w = ui::text_width(axis_px, "+200ms") + axis_gap;
    let plot_x = area.x + pad + axis_w;
    let plot_y = header_y + ui::cap(header_px) + m.px(6.0).max(4.0);
    let plot_w = (area.x + area.w - pad - plot_x).max(1.0);
    let plot_h = (area.y + area.h - pad - plot_y).max(1.0);
    let mid_y = plot_y + plot_h * 0.5;
    let half_h = plot_h * 0.5;

    let max_ms = window_50_ms.max(window_100_ms).max(window_300_ms).max(50.0);

    // Horizontal colored hit-window bands (50 yellow/amber, 100 green, 300 cyan).
    for (window, colour) in [
        (window_50_ms, [220, 175, 60, 32]),
        (window_100_ms, [80, 210, 110, 38]),
        (window_300_ms, [80, 185, 255, 45]),
    ] {
        let band_half = (window / max_ms).clamp(0.0, 1.0) * half_h;
        if band_half > 0.0 {
            batch.rect(plot_x, mid_y - band_half, plot_w, band_half * 2.0, colour);
        }
    }

    // 0 ms center line.
    let center_h = m.px(1.5).max(1.0);
    batch.rect(plot_x, mid_y - center_h * 0.5, plot_w, center_h, [255, 255, 255, 115]);

    // Vertical early/late axis labels (+XXms / 0 / -XXms).
    let axis_right = plot_x - axis_gap;
    let axis_colour = [185, 192, 205, 210];
    let mut label = StackStr::<16>::new();
    let _ = write!(label, "+{:.0}ms", max_ms);
    ui::right_aligned(batch, axis_right, plot_y, axis_px, axis_colour, label.as_str());
    ui::right_aligned(batch, axis_right, mid_y - ui::cap(axis_px) * 0.5, axis_px, axis_colour, "0");
    label.clear();
    let _ = write!(label, "-{:.0}ms", max_ms);
    ui::right_aligned(batch, axis_right, plot_y + plot_h - ui::cap(axis_px), axis_px, axis_colour, label.as_str());

    // Scatter dots for hits and short vertical red ticks for misses.
    let dot_r = m.px(2.4).clamp(1.6, 4.0);
    let miss_w = m.px(2.0).clamp(1.5, 3.0);
    let miss_h = (plot_h * 0.22).clamp(6.0, 18.0);
    for sample in samples {
        let sx = plot_x + sample.time_frac.clamp(0.0, 1.0) * plot_w;
        match sample.result {
            HitResult::Hit300 => {
                let sy = mid_y - (sample.error_ms / max_ms).clamp(-1.0, 1.0) * half_h;
                batch.disc(sx, sy, dot_r, [90, 205, 255, 230], 0);
            }
            HitResult::Hit100 => {
                let sy = mid_y - (sample.error_ms / max_ms).clamp(-1.0, 1.0) * half_h;
                batch.disc(sx, sy, dot_r, [100, 235, 130, 230], 0);
            }
            HitResult::Hit50 => {
                let sy = mid_y - (sample.error_ms / max_ms).clamp(-1.0, 1.0) * half_h;
                batch.disc(sx, sy, dot_r, [255, 210, 80, 230], 0);
            }
            HitResult::Miss => {
                batch.rect(sx - miss_w * 0.5, mid_y - miss_h * 0.5, miss_w, miss_h, [255, 85, 85, 230]);
            }
        }
    }
}

impl Results {
    fn buttons(m: &Metrics) -> [Rect; 2] {
        let (w, h, gap) = (m.px(280.0).min(m.w * 0.45), m.px(54.0), m.px(12.0));
        let x = m.w - w - m.px(24.0);
        [1.0, 0.0].map(|i: f32| Rect::new(x, m.h - m.px(24.0) - h - i * (h + gap), w, h))
    }

    fn watch_button(slot: Rect, skin: &Skin) -> (Rect, Option<Sprite>) {
        if let Some(sprite) = skin.menu.ranking_replay.filter(|s| s.visible()) {
            let scale = (slot.w / sprite.w).min(slot.h / sprite.h);
            let (w, h) = (sprite.w * scale, sprite.h * scale);
            (Rect::new(slot.x + slot.w - w, slot.y + (slot.h - h) * 0.5, w, h), Some(sprite))
        } else {
            // A transparent asset can hide the skin art, but not the action.
            (slot, None)
        }
    }

    fn unstable_rate(&self) -> Option<f64> {
        let (n, sd) = (self.outcome.hit_count, self.outcome.hit_sd_ms);
        if n < 2 || !sd.is_finite() || sd < 0.0 {
            return None;
        }
        // Running reports sample SD (n-1); UR uses all observed hits (n), in map time.
        Some(10.0 * sd * ((n - 1) as f64 / n as f64).sqrt())
    }

    fn back(m: &Metrics, skin: &Skin) -> Rect {
        let unit = m.h / 768.0;
        match skin.menu.back.filter(|s| s.visible()) {
            Some(s) => {
                let h = (s.h * unit).min(m.h * 0.17);
                Rect::new(0.0, m.h - h, s.w * unit * h / (s.h * unit), h)
            }
            None => Rect::new(0.0, m.h - m.h * 0.084, m.osu(86.0), m.h * 0.084),
        }
    }

    pub fn can_watch(&self) -> bool {
        self.watch_available && (self.mods & mods::SPUN_OUT == 0 || self.outcome.replay_saved)
    }

    pub fn update(&mut self, input: &Input, m: &Metrics, skin: &Skin) -> ResultsAction {
        ui::approach(&mut self.shown, 1.0, input.dt, 0.4);
        let back = Self::back(m, skin);
        ui::approach(&mut self.back_hover, input.over(back) as u8 as f32, input.dt, 0.15);
        let [retry, watch_slot] = Self::buttons(m);
        let (watch, _) = Self::watch_button(watch_slot, skin);
        let mut action = ResultsAction::None;
        if input.clicked(back) {
            action = ResultsAction::Back;
        } else if input.clicked(retry) {
            action = ResultsAction::Retry;
        } else if self.can_watch() && input.clicked(watch) {
            action = ResultsAction::Watch;
        }
        for &code in input.keys {
            match code {
                ui::KEY_ENTER | ui::KEY_ESC | ui::KEY_SPACE => action = ResultsAction::Back,
                KEY_R => action = ResultsAction::Retry,
                KEY_W if self.can_watch() => action = ResultsAction::Watch,
                _ => {}
            }
        }
        action
    }

    pub fn draw(&self, batch: &mut Batch, m: &Metrics, skin: &Skin, backdrop: &Backdrop, input: &Input) {
        self.draw_with_background(batch, m, skin, backdrop, input, true);
    }

    #[allow(dead_code)]
    pub fn draw_with_background(
        &self,
        batch: &mut Batch,
        m: &Metrics,
        skin: &Skin,
        backdrop: &Backdrop,
        input: &Input,
        draw_background: bool,
    ) {
        if draw_background {
            backdrop.draw(batch, m, [0x66, 0x66, 0x66, 255]);
        }
        let o = &self.outcome;
        let sum = &o.summary;
        let bar_h = m.osu(59.0).floor();
        let panel_y = bar_h - 1.0;
        let osu = |x: f32| m.osu(x);
        let mut line = StackStr::<200>::new();

        // The panel: 622x505 pixels of image that take 317 of osu!'s.
        let panel_scale = m.image_scale(622.0, 505.0, 317.0);
        match skin.menu.ranking_panel.filter(|s| s.visible()) {
            Some(s) => s.draw_in(batch, 0.0, panel_y, s.w * panel_scale, s.h * panel_scale, ui::WHITE),
            None if skin.menu.ranking_panel.is_some() => {}
            None => {
                let (w, h) = (622.0 * panel_scale, 505.0 * panel_scale);
                batch.rrect(-h * 0.1, panel_y + osu(4.0), w + h * 0.1, h, osu(8.0), [0, 0, 0, 150]);
                batch.rect(0.0, panel_y + osu(240.0), w, osu(1.0).max(1.0), [255, 255, 255, 50]);
            }
        }

        // Numbers in the skin's score font, or in ours at the same size.
        let number = |batch: &mut Batch, x: f32, cy: f32, height: f32, text: &str| match &skin.score {
            Some(digits) => {
                let unit = height / digits.height(1.0).max(1.0);
                digits.draw(batch, x, cy, unit, ui::WHITE, text);
            }
            None => {
                let px = ui::em_for(height * 0.8);
                ui::shadowed(batch, x, cy - ui::cap(px) * 0.5, px, ui::WHITE, text);
            }
        };
        let (big, small) = (osu(26.0), osu(22.0));
        let _ = write!(line, "{:08}", sum.score);
        number(batch, osu(111.0), panel_y + osu(11.0) + big * 0.5, big, line.as_str());

        // Counts: 300, 100 and 50 down the left, misses at the bottom right.
        let unit = m.h / 768.0 * 0.5;
        let labels = [
            ("300", [120, 190, 255, 255]),
            ("100", [110, 230, 120, 255]),
            ("50", [255, 200, 80, 255]),
            ("X", [255, 90, 90, 255]),
        ];
        let cells = [
            (3usize, sum.n300, 40.0, 100.0),
            (2, sum.n100, 40.0, 160.0),
            (1, sum.n50, 40.0, 220.0),
            (0, sum.miss, 240.0, 220.0),
        ];
        for (n, (image, count, x, y)) in cells.into_iter().enumerate() {
            let (cx, cy) = (osu(x), panel_y + osu(y));
            match skin.hit[image].filter(|s| s.visible()) {
                Some(s) => s.draw(batch, cx, cy, unit.min(osu(44.0) / s.h.max(1.0)), ui::WHITE),
                None if skin.hit[image].is_some() => {}
                None => ui::centred(batch, cx, cy, ui::em_for(osu(15.0)), labels[n].1, labels[n].0),
            }
            line.clear();
            let _ = write!(line, "{count}x");
            number(batch, osu(x + 40.0), cy + osu(-16.0) + small * 0.5, small, line.as_str());
        }

        // Combo and accuracy, each under its label.
        let label =
            |batch: &mut Batch, sprite: Option<Sprite>, nominal: (f32, f32), size: f32, x: f32, y: f32, text: &str| {
                match sprite.filter(|s| s.visible()) {
                    Some(s) => {
                        let scale = m.image_scale(nominal.0, nominal.1, size);
                        s.draw(batch, osu(x) + s.w * scale * 0.5, panel_y + osu(y), scale, ui::WHITE);
                    }
                    None if sprite.is_some() => {}
                    None => {
                        let px = ui::em_for(osu(9.0));
                        ui::shadowed(
                            batch,
                            osu(x + 8.0),
                            panel_y + osu(y) - ui::cap(px) * 0.5,
                            px,
                            [220, 220, 220, 255],
                            text,
                        );
                    }
                }
            };
        let old = skin.menu.version <= 1.0 && !skin.name.is_empty();
        let lift = if old { 12.0 } else { 0.0 };
        label(batch, skin.menu.ranking_maxcombo, (162.0, 50.0), 32.0, 4.0, 255.0 + lift, "Combo");
        label(batch, skin.menu.ranking_accuracy, (192.0, 58.0), 36.0, 183.0, 257.0 + lift, "Accuracy");
        line.clear();
        let _ = write!(line, "{}x", sum.max_combo);
        number(batch, osu(15.0), panel_y + osu(270.0) + small * 0.5, small, line.as_str());
        line.clear();
        let _ = write!(line, "{:.2}%", sum.accuracy() * 100.0);
        number(batch, osu(195.0), panel_y + osu(270.0) + small * 0.5, small, line.as_str());

        // The grade.
        let grade = graded(sum, self.mods);
        let (gx, gy) = (m.w - osu(120.0), osu(if old { 170.0 } else { 200.0 }));
        let pop = 1.0 + 0.6 * (1.0 - self.shown).powi(2);
        match skin.menu.grades[grade_index(grade)].filter(|s| s.visible()) {
            Some(s) => {
                s.draw(batch, gx, gy, m.image_scale(369.0, 422.0, 230.0) * pop, ui::alpha(ui::WHITE, self.shown))
            }
            None if skin.menu.grades[grade_index(grade)].is_some() => {}
            None => {
                let letters = grade_letters(grade);
                let px = ui::em_for(osu(150.0)) * pop * if letters.len() > 1 { 0.7 } else { 1.0 };
                ui::centred(batch, gx + px * 0.03, gy + px * 0.03, px, [0, 0, 0, (150.0 * self.shown) as u8], letters);
                ui::centred(batch, gx, gy, px, ui::alpha(grade_colour(grade), self.shown), letters);
            }
        }

        // The mods the play had, from the right edge leftwards.
        let mut mx = m.w - osu(20.0);
        let shown = if self.mods & mods::NIGHTCORE != 0 { self.mods & !mods::DOUBLE_TIME } else { self.mods };
        for (n, (bit, _)) in MOD_IMAGES.iter().enumerate() {
            if shown & bit == 0 {
                continue;
            }
            match skin.menu.mods[n].filter(|s| s.visible()) {
                Some(s) => {
                    let unit = m.h / 768.0;
                    s.draw(batch, mx - s.w * unit * 0.5, osu(260.0), unit, ui::WHITE);
                }
                None if skin.menu.mods[n].is_some() => {}
                None => {
                    let (w, h) = (osu(34.0), osu(22.0));
                    batch.rrect(mx - w, osu(260.0) - h * 0.5, w, h, h * 0.3, [255, 200, 60, 255]);
                    ui::centred(batch, mx - w * 0.5, osu(260.0), ui::em_for(h * 0.5), ui::BLACK, &rsu_formats::osr::mod_names(*bit));
                }
            }
            mx -= osu(20.0);
        }

        // The top: which map, by whom, played by whom and when.
        batch.rect(0.0, 0.0, m.w, bar_h, ui::BLACK);
        let px = (bar_h / 4.4).min(m.px(ui::FONT_SUBTITLE) * 1.3);
        let x = m.px(10.0);
        let step = (bar_h - m.px(8.0)) / 3.0;
        let top = m.px(4.0) + (step - ui::cap(px)) * 0.5;
        ui::text(batch, x, top, px, ui::WHITE, ui::fit(px, &self.title, m.w * 0.7));
        line.clear();
        let _ = write!(line, "Beatmap by {}", self.creator);
        ui::text(batch, x, top + step, px * 0.78, ui::WHITE, line.as_str());
        line.clear();
        let _ = write!(
            line,
            "Played by {} on {}",
            if self.player.is_empty() { "Player" } else { &self.player },
            self.played
        );
        ui::text(batch, x, top + 2.0 * step, px * 0.78, ui::WHITE, line.as_str());
        match skin.menu.ranking_title.filter(|s| s.visible()) {
            Some(s) => {
                let scale = m.image_scale(s.w, s.h, 75.0);
                s.draw_in(batch, m.w - s.w * scale - osu(20.0), 0.0, s.w * scale, s.h * scale, ui::WHITE);
            }
            None if skin.menu.ranking_title.is_some() => {}
            None => ui::right_aligned(
                batch,
                m.w - osu(20.0),
                (bar_h - ui::cap(px * 1.8)) * 0.5,
                px * 1.8,
                ui::WHITE,
                "Ranking",
            ),
        }

        // What rsu adds: how fast the map ran, how the timing was, and what became of the replay.
        let [retry, watch_slot] = Self::buttons(m);
        let px = m.px(ui::FONT_DEFAULT);
        let x = Self::back(m, skin).w + m.px(40.0);
        let width = (retry.x - x - m.px(12.0)).max(0.0);
        let step = ui::cap(px) * 1.45;
        let y = m.h - m.px(24.0) - ui::cap(px);
        let dim = [215, 215, 220, 255];
        let footer = |batch: &mut Batch, y, colour, text: &str| {
            ui::shadowed(batch, x, y, px, colour, ui::fit(px, text, width));
        };
        line.clear();
        let _ = write!(line, "Map speed: {:.2}x", self.map_speed);
        if let Some(ur) = self.unstable_rate() {
            let _ = write!(line, "  |  UR: {ur:.1}");
        }
        footer(batch, y - step * 2.0, dim, line.as_str());
        if o.hit_count > 0 {
            line.clear();
            let side = if o.hit_mean_ms < 0.0 { "early" } else { "late" };
            let _ = write!(line, "Timing: {:.1} ms {side} on average", o.hit_mean_ms.abs());
            footer(batch, y - step, dim, line.as_str());
        }
        let wrong = o.verified == Some(false);
        let status = match (o.replay_saved, o.verified) {
            (_, Some(false)) => "The recording does not reproduce the play",
            (true, Some(true)) => "Replay saved and checked",
            (true, None) => "Replay saved",
            (false, _) => "Replay not saved",
        };
        footer(batch, y, if wrong { [255, 110, 110, 255] } else { dim }, status);

        let (watch, sprite) = Self::watch_button(watch_slot, skin);
        let label_px = m.px(ui::FONT_SUBTITLE) * 0.9;
        ui::button(batch, retry, [70, 120, 60], if self.retry_drops_mods { "Retry: drop mods (R)" } else { "Retry  (R)" }, label_px, input.over(retry));
        if !self.can_watch() {
            ui::button(batch, watch, [65, 65, 65], "Replay unavailable", label_px, false);
        } else if let Some(sprite) = sprite {
            let alpha = if input.over(watch) { 1.0 } else { 0.86 };
            sprite.draw_in(batch, watch.x, watch.y, watch.w, watch.h, ui::alpha(ui::WHITE, alpha));
        } else {
            ui::button(batch, watch, [60, 90, 150], "Watch replay  (W)", label_px, input.over(watch));
        }
        draw_back(batch, m, skin, Self::back(m, skin), self.back_hover);
    }

    #[allow(dead_code)]
    fn hit_error_graph_rect(m: &Metrics) -> Rect {
        let panel_scale = m.image_scale(622.0, 505.0, 317.0);
        let panel_right = 622.0 * panel_scale;
        let [retry, _] = Self::buttons(m);
        let x = panel_right + m.px(24.0);
        let right = m.w - m.px(24.0);
        let y = m.osu(320.0);
        let bottom = retry.y - m.px(16.0);
        Rect::new(x, y, (right - x).max(0.0), (bottom - y).max(0.0))
    }

    #[allow(dead_code)]
    fn pp_badge_rect(m: &Metrics, text_w: f32) -> Rect {
        let panel_scale = m.image_scale(622.0, 505.0, 317.0);
        let min_x = 622.0 * panel_scale + m.px(24.0);
        let right = m.w - m.px(24.0);
        let max_w = (right - min_x).max(0.0);
        let pad_x = m.px(16.0).max(10.0);
        let w = (text_w + pad_x * 2.0).min(max_w);
        let h = m.osu(30.0).min(m.px(40.0)).max(m.px(26.0));
        let y = m.osu(320.0) - h - m.px(10.0);
        Rect::new(right - w, y, w, h)
    }

    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn draw_full(
        &self,
        batch: &mut Batch,
        m: &Metrics,
        skin: &Skin,
        backdrop: &Backdrop,
        input: &Input,
        draw_background: bool,
        samples: &[crate::play::HitSample],
        windows_ms: [f32; 3],
    ) {
        self.draw_full_with_pp(batch, m, skin, backdrop, input, draw_background, samples, windows_ms, None);
    }

    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn draw_full_with_pp(
        &self,
        batch: &mut Batch,
        m: &Metrics,
        skin: &Skin,
        backdrop: &Backdrop,
        input: &Input,
        draw_background: bool,
        samples: &[crate::play::HitSample],
        windows_ms: [f32; 3],
        pp_stars: Option<(f64, f64)>,
    ) {
        self.draw_with_background(batch, m, skin, backdrop, input, draw_background);
        if let Some((pp, stars)) = pp_stars {
            if stars.is_finite() && stars > 0.0 && pp.is_finite() && pp >= 0.0 {
                let mut label = StackStr::<64>::new();
                let _ = write!(label, "{:.0} pp  |  {:.2}*", pp, stars);
                let px = m.px(19.0).clamp(12.0, 24.0);
                let pill = Self::pp_badge_rect(m, ui::text_width(px, label.as_str()));
                if pill.w >= m.px(48.0) && pill.h >= m.px(18.0) {
                    let radius = (pill.h * 0.35).clamp(4.0, 14.0);
                    batch.rrect(pill.x, pill.y, pill.w, pill.h, radius, [14, 18, 28, 210]);
                    batch.frame(pill.x, pill.y, pill.w, pill.h, radius, m.px(1.5).max(1.0), [110, 210, 255, 160]);
                    let pad = m.px(10.0).max(6.0);
                    ui::centred(
                        batch,
                        pill.x + pill.w * 0.5,
                        pill.y + pill.h * 0.5,
                        px,
                        [215, 240, 255, 255],
                        ui::fit(px, label.as_str(), (pill.w - pad).max(0.0)),
                    );
                }
            }
        }
        if samples.is_empty() {
            return;
        }
        let area = Self::hit_error_graph_rect(m);
        if area.w >= m.px(160.0) && area.h >= m.px(70.0) {
            draw_hit_error_graph(
                batch,
                area,
                samples,
                windows_ms[0],
                windows_ms[1],
                windows_ms[2],
                self.outcome.hit_mean_ms,
                self.unstable_rate().unwrap_or(0.0),
                m,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(n300: u32, n100: u32, n50: u32, miss: u32) -> Summary {
        Summary { n300, n100, n50, miss, ..Summary::default() }
    }

    #[test]
    fn grades_follow_the_share_of_300s_and_the_caps() {
        assert_eq!(rank(&s(100, 0, 0, 0)), "SS");
        assert_eq!(rank(&s(95, 5, 0, 0)), "S");
        assert_eq!(rank(&s(95, 4, 0, 1)), "A", "one miss rules out an S");
        assert_eq!(rank(&s(95, 3, 2, 0)), "A", "more than 1% of 50s rules out an S");
        assert_eq!(rank(&s(85, 15, 0, 0)), "A");
        assert_eq!(rank(&s(85, 14, 0, 1)), "B", "over 80% with a miss");
        assert_eq!(rank(&s(75, 25, 0, 0)), "B");
        assert_eq!(rank(&s(75, 24, 0, 1)), "C");
        assert_eq!(rank(&s(61, 0, 0, 39)), "C");
        assert_eq!(rank(&s(60, 40, 0, 0)), "D", "exactly 60% is not more than 60%");
        assert_eq!(rank(&s(0, 0, 0, 0)), "-");
        assert_eq!((grade_index("SS"), grade_index("A"), grade_index("-")), (0, 2, 5));
        assert_eq!((graded(&s(100, 0, 0, 0), mods::HIDDEN), graded(&s(95, 5, 0, 0), mods::HIDDEN)), ("SSH", "SH"));
        assert_eq!(graded(&s(85, 15, 0, 0), mods::HIDDEN), "A");
    }

    fn results() -> Results {
        Results {
            outcome: Outcome {
                summary: s(1, 0, 0, 0),
                hit_mean_ms: 0.0,
                hit_sd_ms: 0.0,
                hit_count: 0,
                verified: None,
                replay_saved: false,
                replay_path: None,
                unix_time: 0,
            },
            title: String::new(),
            creator: String::new(),
            player: String::new(),
            played: date_time(0),
            mods: 0,
            map_speed: 1.0,
            recorded: Vec::new(),
            watch_available: true,
            retry_drops_mods: false,
            stable_frames: None,
            end_time: 0,
            shown: 0.0,
            back_hover: 0.0,
        }
    }

    fn input(x: f32, y: f32, pressed: bool, keys: &[u32]) -> Input<'_> {
        Input { x, y, pressed, down: pressed, scroll: 0.0, keys, text: "", dt: 0.05, now_ns: 0 }
    }

    fn rendered(r: &Results, m: &Metrics, skin: &Skin) -> Vec<rsu_gfx::Inst> {
        let mut store = vec![std::mem::MaybeUninit::<rsu_gfx::Inst>::uninit(); 8192];
        // SAFETY: Batch writes into store, and only the written prefix is read.
        let mut batch = unsafe { Batch::over(store.as_mut_ptr().cast(), store.len()) };
        r.draw(&mut batch, m, skin, &Backdrop::default(), &input(-1.0, -1.0, false, &[]));
        unsafe { std::slice::from_raw_parts(store.as_ptr().cast(), batch.len()) }.to_vec()
    }

    #[test]
    fn results_render_speed_without_inventing_a_spread_for_zero_or_one_hit() {
        let (m, skin) = (Metrics::new(1280.0, 720.0), Skin::default());
        let mut r = results();
        let snapshot = |r: &Results| format!("{:?}", rendered(r, &m, &skin));
        let normal = snapshot(&r);
        r.map_speed = 1.25;
        let faster = snapshot(&r);
        assert!(normal != faster, "speed is shown even on a saved score without timing data");
        r.outcome.hit_sd_ms = 25.0;
        assert!(faster == snapshot(&r), "without hits there is no UR");
        r.outcome.hit_count = 1;
        r.outcome.hit_mean_ms = -12.0;
        let rendered_once = snapshot(&r);
        r.outcome.hit_sd_ms = 0.0;
        assert!(rendered_once == snapshot(&r), "one hit cannot provide a UR");
    }

    #[test]
    fn unstable_rate_uses_measured_population_spread_in_map_time() {
        let mut r = results();
        assert_eq!(r.unstable_rate(), None, "saved replay without timing data");
        let mut hits = rsu_telemetry::Running::default();
        for error in [-10.0, 10.0] {
            hits.push(error);
        }
        r.outcome.hit_count = hits.n();
        r.outcome.hit_sd_ms = hits.stddev();
        r.map_speed = 1.5;
        assert!((r.unstable_rate().unwrap() - 100.0).abs() < 1e-9);
        r.outcome.hit_sd_ms = 0.0;
        assert_eq!(r.unstable_rate(), Some(0.0), "measured zero is not missing data");
        r.outcome.hit_sd_ms = f64::NAN;
        assert_eq!(r.unstable_rate(), None);
    }

    #[test]
    fn missing_saved_replay_cannot_be_watched() {
        let (m, skin) = (Metrics::new(1280.0, 720.0), Skin::default());
        let mut r = results();
        r.outcome.replay_path = Some(std::path::PathBuf::from("missing.osr"));
        r.watch_available = false;
        assert_eq!(r.update(&input(0.0, 0.0, false, &[KEY_W]), &m, &skin), ResultsAction::None);
        let slot = Results::buttons(&m)[1];
        assert_eq!(r.update(&input(slot.x + 5.0, slot.y + 5.0, true, &[]), &m, &skin), ResultsAction::None);
    }

    #[test]
    fn unsaved_spun_out_result_cannot_offer_a_misleading_replay() {
        let (m, skin) = (Metrics::new(1920.0, 1080.0), Skin::default());
        let mut r = results();
        r.mods = 4096;
        assert_eq!(r.update(&input(0.0, 0.0, false, &[KEY_W]), &m, &skin), ResultsAction::None);
        let [_, slot] = Results::buttons(&m);
        assert_eq!(r.update(&input(slot.x + 5.0, slot.y + 5.0, true, &[]), &m, &skin), ResultsAction::None);
        r.outcome.replay_saved = true;
        assert_eq!(r.update(&input(0.0, 0.0, false, &[KEY_W]), &m, &skin), ResultsAction::Watch);
    }

    #[test]
    fn watch_replay_draws_and_clicks_the_same_skin_rectangle() {
        let mut r = results();
        let mut skin = Skin::default();
        let sprite = Sprite { w: 80.0, h: 40.0, uv: [10, 20, 30, 40], page: rsu_gfx::PAGE_UI };
        for (w, h) in [(1920.0, 1080.0), (1280.0, 720.0), (400.0, 720.0)] {
            let m = Metrics::new(w, h);
            let [_, slot] = Results::buttons(&m);
            skin.menu.ranking_replay = Some(sprite);
            let items = rendered(&r, &m, &skin);
            let image = items.iter().find(|item| item.uv == sprite.uv).expect("replay image drawn");
            let [x, y] = image.center;
            assert!((image.half[0] / image.half[1] - 2.0).abs() < 1e-5);
            assert!(slot.contains(x - image.half[0] + 0.01, y - image.half[1] + 0.01));
            assert!(slot.contains(x + image.half[0] - 0.01, y + image.half[1] - 0.01));
            assert_eq!(r.update(&input(x, y, true, &[]), &m, &skin), ResultsAction::Watch);
            let empty = input(slot.x + 1.0, y, true, &[]);
            assert_eq!(r.update(&empty, &m, &skin), ResultsAction::None);
            assert_eq!(r.update(&input(-1.0, -1.0, false, &[KEY_W]), &m, &skin), ResultsAction::Watch);

            skin.menu.ranking_replay = Some(Sprite::default());
            assert!(rendered(&r, &m, &skin).iter().any(|item| item.color == [60, 90, 150, 235]));
            assert_eq!(r.update(&empty, &m, &skin), ResultsAction::Watch);
        }
    }

    #[test]
    fn keys_and_buttons_lead_on() {
        let (m, skin) = (Metrics::new(1920.0, 1080.0), Skin::default());
        let mut r = results();
        assert_eq!(r.update(&input(0.0, 0.0, false, &[KEY_R]), &m, &skin), ResultsAction::Retry);
        assert_eq!(r.update(&input(0.0, 0.0, false, &[KEY_W]), &m, &skin), ResultsAction::Watch);
        assert_eq!(r.update(&input(0.0, 0.0, false, &[ui::KEY_ESC]), &m, &skin), ResultsAction::Back);
        let [retry, watch] = Results::buttons(&m);
        assert!(retry.y < watch.y && watch.y + watch.h < 1080.0);
        assert_eq!(r.update(&input(retry.x + 5.0, retry.y + 5.0, true, &[]), &m, &skin), ResultsAction::Retry);
        assert_eq!(r.update(&input(watch.x + 5.0, watch.y + 5.0, true, &[]), &m, &skin), ResultsAction::Watch);
        assert_eq!(r.update(&input(5.0, 1075.0, true, &[]), &m, &skin), ResultsAction::Back);
        assert_eq!(r.played.len(), 16);
    }

    #[test]
    fn draw_with_background_skips_backdrop_when_disabled() {
        let (m, skin) = (Metrics::new(1280.0, 720.0), Skin::default());
        let r = results();
        let backdrop = Backdrop { w: 1280.0, h: 720.0 };
        let count = |draw_bg: bool| {
            let mut store = vec![std::mem::MaybeUninit::<rsu_gfx::Inst>::uninit(); 8192];
            let mut batch = unsafe { Batch::over(store.as_mut_ptr().cast(), store.len()) };
            r.draw_with_background(&mut batch, &m, &skin, &backdrop, &input(-1.0, -1.0, false, &[]), draw_bg);
            batch.len()
        };
        assert_eq!(count(true) - count(false), 1, "draw_background=false skips only the backdrop quad");
    }

    #[test]
    fn draw_hit_error_graph_omits_empty_samples_and_renders_all_judgement_types() {
        let m = Metrics::new(1280.0, 720.0);
        let area = Rect::new(600.0, 480.0, 650.0, 130.0);

        let mut store = vec![std::mem::MaybeUninit::<rsu_gfx::Inst>::uninit(); 4096];
        let mut batch = unsafe { Batch::over(store.as_mut_ptr().cast(), store.len()) };
        draw_hit_error_graph(&mut batch, area, &[], 31.5, 75.5, 119.5, 0.0, 0.0, &m);
        assert_eq!(batch.len(), 0, "empty samples must emit zero primitives");

        let samples = [
            crate::play::HitSample { time_frac: 0.0, error_ms: -8.0, result: HitResult::Hit300 },
            crate::play::HitSample { time_frac: 0.33, error_ms: 42.0, result: HitResult::Hit100 },
            crate::play::HitSample { time_frac: 0.66, error_ms: -95.0, result: HitResult::Hit50 },
            crate::play::HitSample { time_frac: 1.0, error_ms: 0.0, result: HitResult::Miss },
        ];
        let mut batch = unsafe { Batch::over(store.as_mut_ptr().cast(), store.len()) };
        draw_hit_error_graph(&mut batch, area, &samples, 31.5, 75.5, 119.5, -1.5, 92.4, &m);
        let items = unsafe { std::slice::from_raw_parts(store.as_ptr().cast::<rsu_gfx::Inst>(), batch.len()) };

        assert!(items.iter().any(|v| v.kind == rsu_gfx::KIND_DISC && v.color == [90, 205, 255, 230]), "Hit300 cyan dot");
        assert!(items.iter().any(|v| v.kind == rsu_gfx::KIND_DISC && v.color == [100, 235, 130, 230]), "Hit100 green dot");
        assert!(items.iter().any(|v| v.kind == rsu_gfx::KIND_DISC && v.color == [255, 210, 80, 230]), "Hit50 yellow dot");
        assert!(items.iter().any(|v| v.kind == rsu_gfx::KIND_RECT && v.color == [255, 85, 85, 230]), "Miss red tick");
    }

    #[test]
    fn draw_full_places_graph_cleanly_at_720p_and_1080p_and_skips_when_empty() {
        let r = results();
        let skin = Skin::default();
        let backdrop = Backdrop::default();
        let inp = input(-1.0, -1.0, false, &[]);
        let samples = [
            crate::play::HitSample { time_frac: 0.25, error_ms: 5.0, result: HitResult::Hit300 },
            crate::play::HitSample { time_frac: 0.75, error_ms: 0.0, result: HitResult::Miss },
        ];

        for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0)] {
            let m = Metrics::new(w, h);
            let graph = Results::hit_error_graph_rect(&m);
            let panel_right = 622.0 * m.image_scale(622.0, 505.0, 317.0);
            let [retry, _] = Results::buttons(&m);
            assert!(graph.x > panel_right, "graph must not overlap left panel at {w}x{h}");
            assert!(graph.x + graph.w <= w, "graph must fit within window width at {w}x{h}");
            assert!(graph.y + graph.h < retry.y, "graph must sit above Retry button at {w}x{h}");
            assert!(graph.w >= m.px(160.0) && graph.h >= m.px(70.0), "graph must have readable size at {w}x{h}");

            let mut store = vec![std::mem::MaybeUninit::<rsu_gfx::Inst>::uninit(); 8192];
            let mut b_base = unsafe { Batch::over(store.as_mut_ptr().cast(), store.len()) };
            r.draw_with_background(&mut b_base, &m, &skin, &backdrop, &inp, true);
            let base_len = b_base.len();

            let mut b_empty = unsafe { Batch::over(store.as_mut_ptr().cast(), store.len()) };
            r.draw_full(&mut b_empty, &m, &skin, &backdrop, &inp, true, &[], [31.5, 75.5, 119.5]);
            assert_eq!(b_empty.len(), base_len, "draw_full with empty samples must match draw_with_background");

            let mut b_full = unsafe { Batch::over(store.as_mut_ptr().cast(), store.len()) };
            r.draw_full(&mut b_full, &m, &skin, &backdrop, &inp, true, &samples, [31.5, 75.5, 119.5]);
            assert!(b_full.len() > base_len, "draw_full with samples must emit graph primitives");
        }
    }

    #[test]
    fn draw_full_with_pp_renders_clean_badge_at_720p_and_1080p() {
        let r = results();
        let skin = Skin::default();
        let backdrop = Backdrop::default();
        let inp = input(-1.0, -1.0, false, &[]);
        let samples = [
            crate::play::HitSample { time_frac: 0.25, error_ms: 5.0, result: HitResult::Hit300 },
            crate::play::HitSample { time_frac: 0.75, error_ms: -4.0, result: HitResult::Hit300 },
        ];

        for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0)] {
            let m = Metrics::new(w, h);
            let px = m.px(19.0).clamp(12.0, 24.0);
            let badge = Results::pp_badge_rect(&m, ui::text_width(px, "342 pp  |  5.84*"));
            let graph = Results::hit_error_graph_rect(&m);
            let panel_right = 622.0 * m.image_scale(622.0, 505.0, 317.0);
            let [retry, _] = Results::buttons(&m);

            assert!(badge.x > panel_right, "PP badge must not overlap left panel at {w}x{h}");
            assert!(badge.x + badge.w <= w, "PP badge must fit within window width at {w}x{h}");
            assert!(badge.y + badge.h < graph.y, "PP badge must sit above hit-error graph at {w}x{h}");
            assert!(badge.y + badge.h < retry.y, "PP badge must sit above buttons at {w}x{h}");

            let mut store = vec![std::mem::MaybeUninit::<rsu_gfx::Inst>::uninit(); 8192];
            let mut b_none = unsafe { Batch::over(store.as_mut_ptr().cast(), store.len()) };
            r.draw_full_with_pp(&mut b_none, &m, &skin, &backdrop, &inp, true, &samples, [31.5, 75.5, 119.5], None);
            let none_len = b_none.len();

            let mut b_zero = unsafe { Batch::over(store.as_mut_ptr().cast(), store.len()) };
            r.draw_full_with_pp(&mut b_zero, &m, &skin, &backdrop, &inp, true, &samples, [31.5, 75.5, 119.5], Some((100.0, 0.0)));
            assert_eq!(b_zero.len(), none_len, "stars == 0.0 must not emit PP badge");

            let mut b_pp = unsafe { Batch::over(store.as_mut_ptr().cast(), store.len()) };
            r.draw_full_with_pp(&mut b_pp, &m, &skin, &backdrop, &inp, true, &samples, [31.5, 75.5, 119.5], Some((342.5, 5.84)));
            assert!(b_pp.len() > none_len, "valid pp_stars must emit badge primitives at {w}x{h}");
            let items = unsafe { std::slice::from_raw_parts(store.as_ptr().cast::<rsu_gfx::Inst>(), b_pp.len()) };
            assert!(items.iter().any(|v| v.color == [14, 18, 28, 210]), "PP badge background emitted");
            assert!(items.iter().any(|v| v.color == [110, 210, 255, 160]), "PP badge border emitted");
        }
    }
}
