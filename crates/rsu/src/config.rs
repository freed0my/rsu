//! The settings file: `~/.config/takt/config`, plain `key = value` lines.
//! Everything in it can also be given on the command line; the file is for
//! what should be remembered between runs.

use crate::binds::{self, Binds};
use std::path::PathBuf;

/// Player-owned Song Select layout overrides layered on top of the Classic
/// profile and active skin (`docs/ui-ux-refactor-plan.md`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SongSelectLayout {
    // --- Map list ---
    pub row_height_scale: f32,
    pub list_width_scale: f32,
    pub row_gap_scale: f32,
    pub selected_offset_scale: f32,
    pub show_stars: bool,
    pub show_secondary_meta: bool,
    // --- Scoreboard ---
    pub show_scores: bool,
    pub scores_width_scale: f32,
    pub scores_height_scale: f32,
    pub scores_density: f32,
    // --- Top/bottom blocks ---
    pub show_metadata: bool,
    pub show_search: bool,
    pub show_filters: bool,
    pub show_bottom_buttons: bool,
}

impl Default for SongSelectLayout {
    fn default() -> Self {
        Self {
            row_height_scale: 1.0,
            list_width_scale: 1.0,
            row_gap_scale: 1.0,
            selected_offset_scale: 1.0,
            show_stars: true,
            show_secondary_meta: true,
            show_scores: true,
            scores_width_scale: 1.0,
            scores_height_scale: 1.0,
            scores_density: 1.0,
            show_metadata: true,
            show_search: true,
            show_filters: true,
            show_bottom_buttons: true,
        }
    }
}

/// All extended McOsu settings shared across `Config`, `Tunables`, `Play`,
/// `Browser`, `Menu`, and `Ranking`. Kept `Copy` so `Tunables` stays cheap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct McOsuSettings {
    // --- General ---
    pub pause_on_focus_loss: bool,
    pub import_stable_scores: bool,
    pub import_stable_collections: bool,
    pub use_osu_db: bool,

    // --- Graphics & Display ---
    pub draw_fps: bool,
    pub letterboxing: bool,
    pub letterboxing_offset_x: f32,
    pub letterboxing_offset_y: f32,
    pub snaking_sliders: bool,
    pub slider_shrink: bool,
    pub ui_scale: f32,

    // --- Audio ---
    pub master_inactive: f32,
    pub beatmap_preview_mods_live: bool,
    pub ignore_beatmap_sample_volume: bool,

    // --- Input & Mouse ---
    pub mouse_sensitivity: f32,
    pub disable_mousebuttons: bool,
    pub disable_mousewheel: bool,
    pub confine_cursor_fullscreen: bool,
    pub confine_cursor_windowed: bool,
    pub draw_cursor_ripples: bool,

    // --- Skin & Object Visuals ---
    pub automatic_cursor_size: bool,
    pub draw_cursor_trail: bool,
    pub hide_cursor_during_gameplay: bool,
    pub draw_numbers: bool,
    pub number_scale: f32,
    pub draw_approach_circles: bool,
    pub hitresult_scale: f32,
    pub hitresult_draw_300s: bool,
    pub draw_followpoints: bool,
    pub slider_border_size: f32,
    pub slider_alpha: f32,
    pub slider_body_alpha: f32,
    pub slider_draw_endcircle: bool,
    pub slider_ball_tint_combo: bool,
    pub slider_border_tint_combo: bool,
    pub ignore_beatmap_combo_colors: bool,
    pub circle_rainbow: bool,
    pub slider_rainbow: bool,

    // --- Gameplay & Rules ---
    pub background_fade_during_breaks: bool,
    pub draw_beatmap_background: bool,
    pub show_approach_circle_on_first_hidden: bool,
    pub skip_intro_enabled: bool,
    pub skip_breaks_enabled: bool,
    /// 0 = None, 1 = McOsu, 2 = Stable.
    pub notelock_type: u8,
    /// 0 = None, 1 = VR, 2 = Stable, 3 = Lazer.
    pub drain_type: u8,
    pub drain_kill: bool,
    pub mod_suddendeath_restart: bool,
    pub mod_hd_slider_fast_fade: bool,

    // --- HUD ---
    pub draw_hud: bool,
    pub hud_shift_tab_toggles_everything: bool,
    pub draw_score: bool,
    pub draw_combo: bool,
    pub draw_accuracy: bool,
    pub draw_progressbar: bool,
    pub draw_hiterrorbar: bool,
    pub draw_hiterrorbar_ur: bool,
    pub hiterrorbar_show_miss_window: bool,
    pub draw_scorebar: bool,
    pub draw_scorebar_bg: bool,
    pub draw_inputoverlay: bool,
    pub draw_playfield_border: bool,
    pub playfield_border_size: f32,
    pub hud_scale: f32,
    pub hud_score_scale: f32,
    pub hud_combo_scale: f32,
    pub hud_accuracy_scale: f32,
    pub hud_hiterrorbar_scale: f32,
    pub hud_progressbar_scale: f32,
    pub hud_scorebar_scale: f32,
    pub hud_inputoverlay_scale: f32,
    pub draw_stats_misses: bool,
    pub draw_stats_sliderbreaks: bool,
    pub draw_stats_bpm: bool,
    pub draw_stats_ar: bool,
    pub draw_stats_cs: bool,
    pub draw_stats_od: bool,
    pub draw_stats_hp: bool,
    pub draw_stats_ur: bool,
    pub draw_stats_pp: bool,
    pub draw_stats_perfectpp: bool,
    pub draw_stats_totalstars: bool,
    pub draw_scrubbing_timeline: bool,
    pub draw_scrubbing_timeline_strain_graph: bool,

    // --- Song Browser & Backgrounds ---
    pub draw_songbrowser_background: bool,
    pub draw_menu_background: bool,
    pub draw_ranking_background: bool,
    pub songbrowser_button_anim_x_push: bool,
    pub songbrowser_button_anim_y_curve: bool,

    // --- Song Select Layout ---
    pub layout: SongSelectLayout,
}

impl Default for McOsuSettings {
    fn default() -> Self {
        Self {
            pause_on_focus_loss: true,
            import_stable_scores: true,
            import_stable_collections: true,
            use_osu_db: true,

            draw_fps: true,
            letterboxing: false,
            letterboxing_offset_x: 0.0,
            letterboxing_offset_y: 0.0,
            snaking_sliders: true,
            slider_shrink: false,
            ui_scale: 1.0,

            master_inactive: 0.65,
            beatmap_preview_mods_live: true,
            ignore_beatmap_sample_volume: false,

            mouse_sensitivity: 1.0,
            disable_mousebuttons: false,
            disable_mousewheel: false,
            confine_cursor_fullscreen: true,
            confine_cursor_windowed: false,
            draw_cursor_ripples: false,

            automatic_cursor_size: false,
            draw_cursor_trail: true,
            hide_cursor_during_gameplay: false,
            draw_numbers: true,
            number_scale: 1.0,
            draw_approach_circles: true,
            hitresult_scale: 1.0,
            hitresult_draw_300s: true,
            draw_followpoints: true,
            slider_border_size: 1.0,
            slider_alpha: 1.0,
            slider_body_alpha: 1.0,
            slider_draw_endcircle: true,
            slider_ball_tint_combo: true,
            slider_border_tint_combo: false,
            ignore_beatmap_combo_colors: true,
            circle_rainbow: false,
            slider_rainbow: false,

            background_fade_during_breaks: true,
            draw_beatmap_background: true,
            show_approach_circle_on_first_hidden: true,
            skip_intro_enabled: true,
            skip_breaks_enabled: true,
            notelock_type: 2,
            drain_type: 2,
            drain_kill: true,
            mod_suddendeath_restart: false,
            mod_hd_slider_fast_fade: false,

            draw_hud: true,
            hud_shift_tab_toggles_everything: true,
            draw_score: true,
            draw_combo: true,
            draw_accuracy: true,
            draw_progressbar: true,
            draw_hiterrorbar: true,
            draw_hiterrorbar_ur: false,
            hiterrorbar_show_miss_window: false,
            draw_scorebar: true,
            draw_scorebar_bg: true,
            draw_inputoverlay: false,
            draw_playfield_border: false,
            playfield_border_size: 5.0,
            hud_scale: 1.0,
            hud_score_scale: 1.0,
            hud_combo_scale: 1.0,
            hud_accuracy_scale: 1.0,
            hud_hiterrorbar_scale: 1.0,
            hud_progressbar_scale: 1.0,
            hud_scorebar_scale: 1.0,
            hud_inputoverlay_scale: 1.0,
            draw_stats_misses: false,
            draw_stats_sliderbreaks: false,
            draw_stats_bpm: false,
            draw_stats_ar: false,
            draw_stats_cs: false,
            draw_stats_od: false,
            draw_stats_hp: false,
            draw_stats_ur: false,
            draw_stats_pp: false,
            draw_stats_perfectpp: false,
            draw_stats_totalstars: false,
            draw_scrubbing_timeline: true,
            draw_scrubbing_timeline_strain_graph: true,

            draw_songbrowser_background: true,
            draw_menu_background: true,
            draw_ranking_background: true,
            songbrowser_button_anim_x_push: true,
            songbrowser_button_anim_y_curve: true,

            layout: SongSelectLayout::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// The osu! Songs folder beatmaps are looked up in.
    pub songs: Option<PathBuf>,
    /// A skin folder, or the name of one next to the Songs folder.
    pub skin: Option<String>,
    /// Player name shown in scores and saved in replays (defaults to $USER).
    pub player_name: Option<String>,
    pub songselect_top: bool,
    pub songselect_bottom: bool,
    /// Universal offset: positive judges inputs as earlier.
    pub offset_ms: f64,
    pub music_volume: f32,
    pub effect_volume: f32,
    /// Applies to both of the above.
    pub master_volume: f32,
    /// Play the samples and follow the per-object sound settings a beatmap
    /// brings, as osu! does. Off: only the skin's sounds, chosen the way
    /// McOsu chooses them.
    pub beatmap_hitsounds: bool,
    /// How much of a beatmap's background is taken away during play, 0..1.
    pub background_dim: f32,
    /// Cursor size as a multiple of the skin's image (McOsu `osu_cursor_scale`).
    pub cursor_scale: f32,
    /// Force a smooth cursor trail during replay playback.
    pub replay_smooth_trail: bool,
    /// The order of the song browser, by `browser::Sort::name`.
    pub sort: Option<String>,
    /// How the song browser divides the list, by `browser::Group::name`.
    pub group: Option<String>,
    /// Frame limit for the modes that do not wait for the display; 0 is
    /// none. Unset: what the command line says (1000 by default).
    pub fps_cap: Option<u32>,
    pub screen_mode: ScreenMode,
    pub performance: Performance,
    /// Keys and buttons, in the order of `binds::ACTIONS`.
    pub binds: Binds,
    /// Extended McOsu settings.
    pub extra: McOsuSettings,
}

impl Default for Config {
    fn default() -> Self {
        // Volumes as McOsu has them out of the box.
        Config {
            songs: None,
            skin: None,
            player_name: None,
            songselect_top: false,
            songselect_bottom: false,
            offset_ms: 0.0,
            music_volume: 0.4,
            effect_volume: 1.0,
            master_volume: 1.0,
            beatmap_hitsounds: false,
            background_dim: 0.75,
            cursor_scale: 1.5,
            replay_smooth_trail: false,
            sort: None,
            group: None,
            fps_cap: None,
            screen_mode: ScreenMode::default(),
            performance: Performance::default(),
            binds: binds::defaults(),
            extra: McOsuSettings::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScreenMode {
    Windowed,
    #[default]
    Borderless,
    Exclusive,
}

impl ScreenMode {
    pub fn label(self) -> &'static str {
        match self { Self::Windowed => "Windowed", Self::Borderless => "Borderless", Self::Exclusive => "Exclusive" }
    }

    #[cfg(any(windows, test))]
    pub fn next(self) -> Self {
        match self { Self::Windowed => Self::Borderless, Self::Borderless => Self::Exclusive, Self::Exclusive => Self::Windowed }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Performance {
    pub profile: u8,
    pub flags: u8,
    pub reflex: ReflexMode,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReflexMode {
    #[default]
    Off,
    On,
    Boost,
}

impl ReflexMode {
    pub fn label(self) -> &'static str {
        match self { Self::Off => "Off", Self::On => "On", Self::Boost => "Boost" }
    }

    #[cfg(any(windows, test))]
    pub fn next(self) -> Self {
        match self { Self::Off => Self::On, Self::On => Self::Boost, Self::Boost => Self::Off }
    }
}

impl Performance {
    pub const NAMES: [&'static str; 4] = ["Compatibility", "Balanced", "Competitive", "Custom"];
    #[cfg(any(windows, test))]
    pub const OPTIONS: [(&'static str, &'static str); 8] = [
        ("Raw Input", "RSU_RAW_INPUT"), ("Relative mouse", "RSU_RAW_MOUSE"),
        ("WASAPI low latency", "RSU_WASAPI"), ("MMCSS", "RSU_MMCSS"),
        ("High resolution timer", "RSU_HIRES"), ("Adaptive pacing", "RSU_ADAPTIVE_PACING"),
        ("Vulkan Present Wait", "RSU_PRESENT_WAIT"),
        ("Early GPU wait (restart)", "RSU_EARLY_WAIT"),
    ];
    #[cfg(any(windows, test))]
    pub fn mask(self) -> u8 {
        match self.profile {
            1 => 0b0011000, // MMCSS + timer
            2 => 0b0111101, // add Raw Input, WASAPI low, adaptive pacing
            3 => if self.flags & 2 != 0 { self.flags | 1 } else { self.flags },
            _ => 0,
        }
    }
    #[cfg(any(windows, test))]
    fn reflex_request(self, overridden: bool) -> Option<&'static str> {
        if overridden || self.profile != 3 { return None; }
        match self.reflex {
            ReflexMode::Off => None,
            ReflexMode::On => Some("on"),
            ReflexMode::Boost => Some("boost"),
        }
    }

    #[cfg(windows)]
    pub fn apply(self) {
        if let Some(mode) = self.reflex_request(std::env::var_os("RSU_REFLEX").is_some()) {
            std::env::set_var("RSU_REFLEX", mode);
        }
        for (i, (_, key)) in Self::OPTIONS.iter().enumerate() {
            if self.mask() & (1 << i) != 0 && std::env::var_os(key).is_none() {
                std::env::set_var(key, if *key == "RSU_WASAPI" { "low" } else { "1" });
            }
        }
    }
}

impl Config {
    pub fn path() -> Option<PathBuf> {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .or_else(|| if cfg!(windows) { std::env::var_os("APPDATA").map(PathBuf::from) } else { None })
            .map(|d| d.join("takt/config"))
    }

    pub fn parse(text: &str) -> Config {
        let mut c = Config::default();
        let mut current = false;
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let (key, value) = (key.trim(), value.trim());
            if key.starts_with('#') || value.is_empty() {
                continue;
            }
            let flag = value == "1" || value == "true";
            let fval = |cur: f32, lo: f32, hi: f32| value.parse::<f32>().ok().filter(|v| v.is_finite()).map_or(cur, |v| v.clamp(lo, hi));
            match key {
                "songs" => c.songs = Some(value.into()),
                "skin" => c.skin = Some(value.into()),
                "player_name" => c.player_name = Some(value.into()),
                "songselect_top" => c.songselect_top = flag,
                "songselect_bottom" => c.songselect_bottom = flag,
                "offset_ms" => c.offset_ms = value.parse().unwrap_or(0.0),
                "music_volume" => c.music_volume = value.parse().unwrap_or(c.music_volume),
                "effect_volume" => c.effect_volume = value.parse().unwrap_or(c.effect_volume),
                "master_volume" => c.master_volume = fval(c.master_volume, 0.0, 1.0),
                "beatmap_hitsounds" => c.beatmap_hitsounds = flag,
                "background_dim" => c.background_dim = fval(c.background_dim, 0.0, 1.0),
                "cursor_scale" => c.cursor_scale = fval(c.cursor_scale, 0.1, 3.0),
                "replay_smooth_trail" => c.replay_smooth_trail = flag,
                "sort" => c.sort = Some(value.into()),
                "group" => c.group = Some(value.into()),
                "fps_cap" => c.fps_cap = value.parse().ok(),
                "performance_profile" => c.performance.profile = Performance::NAMES.iter().position(|v| v.eq_ignore_ascii_case(value)).unwrap_or(0) as u8,
                // Keep bit 7 separate: older configs ignored it, even for flags = 255.
                "performance_flags" => c.performance.flags = (c.performance.flags & 128) | (value.parse::<u8>().unwrap_or(0) & 127),
                "screen_mode" => c.screen_mode = match value.to_ascii_lowercase().as_str() {
                    "windowed" => ScreenMode::Windowed,
                    "borderless" => ScreenMode::Borderless,
                    "exclusive" => ScreenMode::Exclusive,
                    _ => ScreenMode::default(),
                },
                "performance_reflex" => c.performance.reflex = match value.to_ascii_lowercase().as_str() {
                    "on" => ReflexMode::On,
                    "boost" => ReflexMode::Boost,
                    _ => ReflexMode::Off,
                },
                "performance_early_wait" => {
                    c.performance.flags &= 127;
                    if value.eq_ignore_ascii_case("true") || value == "1" { c.performance.flags |= 128; }
                }
                "format" => current = value == "2",
                "pause_on_focus_loss" => c.extra.pause_on_focus_loss = flag,
                "import_stable_scores" => c.extra.import_stable_scores = flag,
                "import_stable_collections" => c.extra.import_stable_collections = flag,
                "use_osu_db" => c.extra.use_osu_db = flag,
                "draw_fps" => c.extra.draw_fps = flag,
                "letterboxing" => c.extra.letterboxing = flag,
                "letterboxing_offset_x" => c.extra.letterboxing_offset_x = fval(c.extra.letterboxing_offset_x, -1.0, 1.0),
                "letterboxing_offset_y" => c.extra.letterboxing_offset_y = fval(c.extra.letterboxing_offset_y, -1.0, 1.0),
                "snaking_sliders" => c.extra.snaking_sliders = flag,
                "slider_shrink" => c.extra.slider_shrink = flag,
                "ui_scale" => c.extra.ui_scale = fval(c.extra.ui_scale, 0.5, 2.0),
                "master_inactive" => c.extra.master_inactive = fval(c.extra.master_inactive, 0.0, 1.0),
                "beatmap_preview_mods_live" => c.extra.beatmap_preview_mods_live = flag,
                "ignore_beatmap_sample_volume" => c.extra.ignore_beatmap_sample_volume = flag,
                "mouse_sensitivity" => c.extra.mouse_sensitivity = fval(c.extra.mouse_sensitivity, 0.1, 6.0),
                "disable_mousebuttons" => c.extra.disable_mousebuttons = flag,
                "disable_mousewheel" => c.extra.disable_mousewheel = flag,
                "confine_cursor_fullscreen" => c.extra.confine_cursor_fullscreen = flag,
                "confine_cursor_windowed" => c.extra.confine_cursor_windowed = flag,
                "draw_cursor_ripples" => c.extra.draw_cursor_ripples = flag,
                "automatic_cursor_size" => c.extra.automatic_cursor_size = flag,
                "draw_cursor_trail" => c.extra.draw_cursor_trail = flag,
                "hide_cursor_during_gameplay" => c.extra.hide_cursor_during_gameplay = flag,
                "draw_numbers" => c.extra.draw_numbers = flag,
                "number_scale" => c.extra.number_scale = fval(c.extra.number_scale, 0.25, 2.5),
                "draw_approach_circles" => c.extra.draw_approach_circles = flag,
                "hitresult_scale" => c.extra.hitresult_scale = fval(c.extra.hitresult_scale, 0.25, 2.5),
                "hitresult_draw_300s" => c.extra.hitresult_draw_300s = flag,
                "draw_followpoints" => c.extra.draw_followpoints = flag,
                "slider_border_size" => c.extra.slider_border_size = fval(c.extra.slider_border_size, 0.2, 3.0),
                "slider_alpha" => c.extra.slider_alpha = fval(c.extra.slider_alpha, 0.1, 1.0),
                "slider_body_alpha" => c.extra.slider_body_alpha = fval(c.extra.slider_body_alpha, 0.0, 1.0),
                "slider_draw_endcircle" => c.extra.slider_draw_endcircle = flag,
                "slider_ball_tint_combo" => c.extra.slider_ball_tint_combo = flag,
                "slider_border_tint_combo" => c.extra.slider_border_tint_combo = flag,
                "ignore_beatmap_combo_colors" => c.extra.ignore_beatmap_combo_colors = flag,
                "circle_rainbow" => c.extra.circle_rainbow = flag,
                "slider_rainbow" => c.extra.slider_rainbow = flag,
                "background_fade_during_breaks" => c.extra.background_fade_during_breaks = flag,
                "draw_beatmap_background" => c.extra.draw_beatmap_background = flag,
                "show_approach_circle_on_first_hidden" => c.extra.show_approach_circle_on_first_hidden = flag,
                "skip_intro_enabled" => c.extra.skip_intro_enabled = flag,
                "skip_breaks_enabled" => c.extra.skip_breaks_enabled = flag,
                "notelock_type" => c.extra.notelock_type = value.parse::<u8>().unwrap_or(c.extra.notelock_type).min(2),
                "drain_type" => c.extra.drain_type = value.parse::<u8>().unwrap_or(c.extra.drain_type).min(3),
                "drain_kill" => c.extra.drain_kill = flag,
                "mod_suddendeath_restart" => c.extra.mod_suddendeath_restart = flag,
                "mod_hd_slider_fast_fade" => c.extra.mod_hd_slider_fast_fade = flag,
                "draw_hud" => c.extra.draw_hud = flag,
                "hud_shift_tab_toggles_everything" => c.extra.hud_shift_tab_toggles_everything = flag,
                "draw_score" => c.extra.draw_score = flag,
                "draw_combo" => c.extra.draw_combo = flag,
                "draw_accuracy" => c.extra.draw_accuracy = flag,
                "draw_progressbar" => c.extra.draw_progressbar = flag,
                "draw_hiterrorbar" => c.extra.draw_hiterrorbar = flag,
                "draw_hiterrorbar_ur" => c.extra.draw_hiterrorbar_ur = flag,
                "hiterrorbar_show_miss_window" => c.extra.hiterrorbar_show_miss_window = flag,
                "draw_scorebar" => c.extra.draw_scorebar = flag,
                "draw_scorebar_bg" => c.extra.draw_scorebar_bg = flag,
                "draw_inputoverlay" => c.extra.draw_inputoverlay = flag,
                "draw_playfield_border" => c.extra.draw_playfield_border = flag,
                "playfield_border_size" => c.extra.playfield_border_size = fval(c.extra.playfield_border_size, 1.0, 20.0),
                "hud_scale" => c.extra.hud_scale = fval(c.extra.hud_scale, 0.25, 2.5),
                "hud_score_scale" => c.extra.hud_score_scale = fval(c.extra.hud_score_scale, 0.25, 2.5),
                "hud_combo_scale" => c.extra.hud_combo_scale = fval(c.extra.hud_combo_scale, 0.25, 2.5),
                "hud_accuracy_scale" => c.extra.hud_accuracy_scale = fval(c.extra.hud_accuracy_scale, 0.25, 2.5),
                "hud_hiterrorbar_scale" => c.extra.hud_hiterrorbar_scale = fval(c.extra.hud_hiterrorbar_scale, 0.25, 2.5),
                "hud_progressbar_scale" => c.extra.hud_progressbar_scale = fval(c.extra.hud_progressbar_scale, 0.25, 2.5),
                "hud_scorebar_scale" => c.extra.hud_scorebar_scale = fval(c.extra.hud_scorebar_scale, 0.25, 2.5),
                "hud_inputoverlay_scale" => c.extra.hud_inputoverlay_scale = fval(c.extra.hud_inputoverlay_scale, 0.25, 2.5),
                "draw_stats_misses" => c.extra.draw_stats_misses = flag,
                "draw_stats_sliderbreaks" => c.extra.draw_stats_sliderbreaks = flag,
                "draw_stats_bpm" => c.extra.draw_stats_bpm = flag,
                "draw_stats_ar" => c.extra.draw_stats_ar = flag,
                "draw_stats_cs" => c.extra.draw_stats_cs = flag,
                "draw_stats_od" => c.extra.draw_stats_od = flag,
                "draw_stats_hp" => c.extra.draw_stats_hp = flag,
                "draw_stats_ur" => c.extra.draw_stats_ur = flag,
                "draw_stats_pp" => c.extra.draw_stats_pp = flag,
                "draw_stats_perfectpp" => c.extra.draw_stats_perfectpp = flag,
                "draw_stats_totalstars" => c.extra.draw_stats_totalstars = flag,
                "draw_scrubbing_timeline" => c.extra.draw_scrubbing_timeline = flag,
                "draw_scrubbing_timeline_strain_graph" => c.extra.draw_scrubbing_timeline_strain_graph = flag,
                "draw_songbrowser_background" => c.extra.draw_songbrowser_background = flag,
                "draw_menu_background" => c.extra.draw_menu_background = flag,
                "draw_ranking_background" => c.extra.draw_ranking_background = flag,
                "songbrowser_button_anim_x_push" => c.extra.songbrowser_button_anim_x_push = flag,
                "songbrowser_button_anim_y_curve" => c.extra.songbrowser_button_anim_y_curve = flag,
                "layout_row_height_scale" => c.extra.layout.row_height_scale = fval(c.extra.layout.row_height_scale, 0.6, 1.8),
                "layout_list_width_scale" => c.extra.layout.list_width_scale = fval(c.extra.layout.list_width_scale, 0.6, 1.5),
                "layout_row_gap_scale" => c.extra.layout.row_gap_scale = fval(c.extra.layout.row_gap_scale, 0.0, 2.0),
                "layout_selected_offset_scale" => c.extra.layout.selected_offset_scale = fval(c.extra.layout.selected_offset_scale, 0.0, 2.0),
                "layout_show_stars" => c.extra.layout.show_stars = flag,
                "layout_show_secondary_meta" => c.extra.layout.show_secondary_meta = flag,
                "layout_show_scores" => c.extra.layout.show_scores = flag,
                "layout_scores_width_scale" => c.extra.layout.scores_width_scale = fval(c.extra.layout.scores_width_scale, 0.6, 1.6),
                "layout_scores_height_scale" => c.extra.layout.scores_height_scale = fval(c.extra.layout.scores_height_scale, 0.5, 1.5),
                "layout_scores_density" => c.extra.layout.scores_density = fval(c.extra.layout.scores_density, 0.7, 1.5),
                "layout_show_metadata" => c.extra.layout.show_metadata = flag,
                "layout_show_search" => c.extra.layout.show_search = flag,
                "layout_show_filters" => c.extra.layout.show_filters = flag,
                "layout_show_bottom_buttons" => c.extra.layout.show_bottom_buttons = flag,
                other => {
                    if let Some(i) = binds::ACTIONS.iter().position(|a| a.key == other) {
                        c.binds[i] = value.parse().unwrap_or(c.binds[i]);
                    }
                }
            }
        }
        // Earlier versions wrote their defaults (0.5 and 0.5) into every
        // settings file without anyone having chosen them; in a file of
        // that time the pair is read as "not set".
        if !current && (c.music_volume, c.effect_volume) == (0.5, 0.5) {
            (c.music_volume, c.effect_volume) = (Config::default().music_volume, Config::default().effect_volume);
        }
        c
    }

    pub fn render(&self) -> String {
        let mut out = String::from("# rsu settings. Lines are `key = value`.\nformat = 2\n");
        if let Some(songs) = &self.songs {
            out += &format!("songs = {}\n", songs.display());
        }
        if let Some(skin) = &self.skin {
            out += &format!("skin = {skin}\n");
        }
        if let Some(name) = &self.player_name {
            out += &format!("player_name = {name}\n");
        }
        out += &format!("songselect_top = {}\n", self.songselect_top as u8);
        out += &format!("songselect_bottom = {}\n", self.songselect_bottom as u8);
        out += &format!("offset_ms = {:.1}\n", self.offset_ms);
        out += &format!("music_volume = {}\n", self.music_volume);
        out += &format!("effect_volume = {}\n", self.effect_volume);
        out += &format!("master_volume = {}\n", self.master_volume);
        out += &format!("beatmap_hitsounds = {}\n", self.beatmap_hitsounds as u8);
        out += &format!("background_dim = {}\n", self.background_dim);
        out += &format!("cursor_scale = {}\n", self.cursor_scale);
        out += &format!("replay_smooth_trail = {}\n", self.replay_smooth_trail as u8);
        if let Some(sort) = &self.sort {
            out += &format!("sort = {sort}\n");
        }
        if let Some(group) = &self.group {
            out += &format!("group = {group}\n");
        }
        out += &format!("screen_mode = {}\n", self.screen_mode.label().to_ascii_lowercase());
        if self.performance != Performance::default() {
            out += &format!("performance_profile = {}\nperformance_flags = {}\n",
                Performance::NAMES[self.performance.profile as usize].to_ascii_lowercase(), self.performance.flags & 127);
            if self.performance.reflex != ReflexMode::Off {
                out += &format!("performance_reflex = {}\n", self.performance.reflex.label().to_ascii_lowercase());
            }
            if self.performance.flags & 128 != 0 {
                out += "performance_early_wait = true\n";
            }
        }
        if let Some(cap) = self.fps_cap {
            out += &format!("fps_cap = {cap}\n");
        }
        for (action, code) in binds::ACTIONS.iter().zip(self.binds) {
            out += &format!("{} = {code}\n", action.key);
        }
        let e = &self.extra;
        out += &format!("pause_on_focus_loss = {}\n", e.pause_on_focus_loss as u8);
        out += &format!("import_stable_scores = {}\n", e.import_stable_scores as u8);
        out += &format!("import_stable_collections = {}\n", e.import_stable_collections as u8);
        out += &format!("use_osu_db = {}\n", e.use_osu_db as u8);
        out += &format!("draw_fps = {}\n", e.draw_fps as u8);
        out += &format!("letterboxing = {}\n", e.letterboxing as u8);
        out += &format!("letterboxing_offset_x = {}\n", e.letterboxing_offset_x);
        out += &format!("letterboxing_offset_y = {}\n", e.letterboxing_offset_y);
        out += &format!("snaking_sliders = {}\n", e.snaking_sliders as u8);
        out += &format!("slider_shrink = {}\n", e.slider_shrink as u8);
        out += &format!("ui_scale = {}\n", e.ui_scale);
        out += &format!("master_inactive = {}\n", e.master_inactive);
        out += &format!("beatmap_preview_mods_live = {}\n", e.beatmap_preview_mods_live as u8);
        out += &format!("ignore_beatmap_sample_volume = {}\n", e.ignore_beatmap_sample_volume as u8);
        out += &format!("mouse_sensitivity = {}\n", e.mouse_sensitivity);
        out += &format!("disable_mousebuttons = {}\n", e.disable_mousebuttons as u8);
        out += &format!("disable_mousewheel = {}\n", e.disable_mousewheel as u8);
        out += &format!("confine_cursor_fullscreen = {}\n", e.confine_cursor_fullscreen as u8);
        out += &format!("confine_cursor_windowed = {}\n", e.confine_cursor_windowed as u8);
        out += &format!("draw_cursor_ripples = {}\n", e.draw_cursor_ripples as u8);
        out += &format!("automatic_cursor_size = {}\n", e.automatic_cursor_size as u8);
        out += &format!("draw_cursor_trail = {}\n", e.draw_cursor_trail as u8);
        out += &format!("hide_cursor_during_gameplay = {}\n", e.hide_cursor_during_gameplay as u8);
        out += &format!("draw_numbers = {}\n", e.draw_numbers as u8);
        out += &format!("number_scale = {}\n", e.number_scale);
        out += &format!("draw_approach_circles = {}\n", e.draw_approach_circles as u8);
        out += &format!("hitresult_scale = {}\n", e.hitresult_scale);
        out += &format!("hitresult_draw_300s = {}\n", e.hitresult_draw_300s as u8);
        out += &format!("draw_followpoints = {}\n", e.draw_followpoints as u8);
        out += &format!("slider_border_size = {}\n", e.slider_border_size);
        out += &format!("slider_alpha = {}\n", e.slider_alpha);
        out += &format!("slider_body_alpha = {}\n", e.slider_body_alpha);
        out += &format!("slider_draw_endcircle = {}\n", e.slider_draw_endcircle as u8);
        out += &format!("slider_ball_tint_combo = {}\n", e.slider_ball_tint_combo as u8);
        out += &format!("slider_border_tint_combo = {}\n", e.slider_border_tint_combo as u8);
        out += &format!("ignore_beatmap_combo_colors = {}\n", e.ignore_beatmap_combo_colors as u8);
        out += &format!("circle_rainbow = {}\n", e.circle_rainbow as u8);
        out += &format!("slider_rainbow = {}\n", e.slider_rainbow as u8);
        out += &format!("background_fade_during_breaks = {}\n", e.background_fade_during_breaks as u8);
        out += &format!("draw_beatmap_background = {}\n", e.draw_beatmap_background as u8);
        out += &format!("show_approach_circle_on_first_hidden = {}\n", e.show_approach_circle_on_first_hidden as u8);
        out += &format!("skip_intro_enabled = {}\n", e.skip_intro_enabled as u8);
        out += &format!("skip_breaks_enabled = {}\n", e.skip_breaks_enabled as u8);
        out += &format!("notelock_type = {}\n", e.notelock_type);
        out += &format!("drain_type = {}\n", e.drain_type);
        out += &format!("drain_kill = {}\n", e.drain_kill as u8);
        out += &format!("mod_suddendeath_restart = {}\n", e.mod_suddendeath_restart as u8);
        out += &format!("mod_hd_slider_fast_fade = {}\n", e.mod_hd_slider_fast_fade as u8);
        out += &format!("draw_hud = {}\n", e.draw_hud as u8);
        out += &format!("hud_shift_tab_toggles_everything = {}\n", e.hud_shift_tab_toggles_everything as u8);
        out += &format!("draw_score = {}\n", e.draw_score as u8);
        out += &format!("draw_combo = {}\n", e.draw_combo as u8);
        out += &format!("draw_accuracy = {}\n", e.draw_accuracy as u8);
        out += &format!("draw_progressbar = {}\n", e.draw_progressbar as u8);
        out += &format!("draw_hiterrorbar = {}\n", e.draw_hiterrorbar as u8);
        out += &format!("draw_hiterrorbar_ur = {}\n", e.draw_hiterrorbar_ur as u8);
        out += &format!("hiterrorbar_show_miss_window = {}\n", e.hiterrorbar_show_miss_window as u8);
        out += &format!("draw_scorebar = {}\n", e.draw_scorebar as u8);
        out += &format!("draw_scorebar_bg = {}\n", e.draw_scorebar_bg as u8);
        out += &format!("draw_inputoverlay = {}\n", e.draw_inputoverlay as u8);
        out += &format!("draw_playfield_border = {}\n", e.draw_playfield_border as u8);
        out += &format!("playfield_border_size = {}\n", e.playfield_border_size);
        out += &format!("hud_scale = {}\n", e.hud_scale);
        out += &format!("hud_score_scale = {}\n", e.hud_score_scale);
        out += &format!("hud_combo_scale = {}\n", e.hud_combo_scale);
        out += &format!("hud_accuracy_scale = {}\n", e.hud_accuracy_scale);
        out += &format!("hud_hiterrorbar_scale = {}\n", e.hud_hiterrorbar_scale);
        out += &format!("hud_progressbar_scale = {}\n", e.hud_progressbar_scale);
        out += &format!("hud_scorebar_scale = {}\n", e.hud_scorebar_scale);
        out += &format!("hud_inputoverlay_scale = {}\n", e.hud_inputoverlay_scale);
        out += &format!("draw_stats_misses = {}\n", e.draw_stats_misses as u8);
        out += &format!("draw_stats_sliderbreaks = {}\n", e.draw_stats_sliderbreaks as u8);
        out += &format!("draw_stats_bpm = {}\n", e.draw_stats_bpm as u8);
        out += &format!("draw_stats_ar = {}\n", e.draw_stats_ar as u8);
        out += &format!("draw_stats_cs = {}\n", e.draw_stats_cs as u8);
        out += &format!("draw_stats_od = {}\n", e.draw_stats_od as u8);
        out += &format!("draw_stats_hp = {}\n", e.draw_stats_hp as u8);
        out += &format!("draw_stats_ur = {}\n", e.draw_stats_ur as u8);
        out += &format!("draw_stats_pp = {}\n", e.draw_stats_pp as u8);
        out += &format!("draw_stats_perfectpp = {}\n", e.draw_stats_perfectpp as u8);
        out += &format!("draw_stats_totalstars = {}\n", e.draw_stats_totalstars as u8);
        out += &format!("draw_scrubbing_timeline = {}\n", e.draw_scrubbing_timeline as u8);
        out += &format!("draw_scrubbing_timeline_strain_graph = {}\n", e.draw_scrubbing_timeline_strain_graph as u8);
        out += &format!("draw_songbrowser_background = {}\n", e.draw_songbrowser_background as u8);
        out += &format!("draw_menu_background = {}\n", e.draw_menu_background as u8);
        out += &format!("draw_ranking_background = {}\n", e.draw_ranking_background as u8);
        out += &format!("songbrowser_button_anim_x_push = {}\n", e.songbrowser_button_anim_x_push as u8);
        out += &format!("songbrowser_button_anim_y_curve = {}\n", e.songbrowser_button_anim_y_curve as u8);
        let l = &e.layout;
        out += &format!("layout_row_height_scale = {}\n", l.row_height_scale);
        out += &format!("layout_list_width_scale = {}\n", l.list_width_scale);
        out += &format!("layout_row_gap_scale = {}\n", l.row_gap_scale);
        out += &format!("layout_selected_offset_scale = {}\n", l.selected_offset_scale);
        out += &format!("layout_show_stars = {}\n", l.show_stars as u8);
        out += &format!("layout_show_secondary_meta = {}\n", l.show_secondary_meta as u8);
        out += &format!("layout_show_scores = {}\n", l.show_scores as u8);
        out += &format!("layout_scores_width_scale = {}\n", l.scores_width_scale);
        out += &format!("layout_scores_height_scale = {}\n", l.scores_height_scale);
        out += &format!("layout_scores_density = {}\n", l.scores_density);
        out += &format!("layout_show_metadata = {}\n", l.show_metadata as u8);
        out += &format!("layout_show_search = {}\n", l.show_search as u8);
        out += &format!("layout_show_filters = {}\n", l.show_filters as u8);
        out += &format!("layout_show_bottom_buttons = {}\n", l.show_bottom_buttons as u8);
        out
    }

    pub fn load() -> Config {
        Config::path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| Config::parse(&t)).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Config::path().ok_or_else(|| std::io::Error::other("no home directory"))?;
        self.save_to(&path)
    }

    fn save_to(&self, path: &std::path::Path) -> std::io::Result<()> {
        use std::{fs, io};
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let text = self.render();
        // Serialize competing saves, including rotation of the previous version.
        let lock = fs::File::options().write(true).create(true).truncate(false)
            .open(path.with_extension("lock"))?;
        lock.try_lock().map_err(io::Error::from)?;
        match fs::symlink_metadata(path) {
            Ok(m) if !m.is_file() => return Err(io::Error::other("not a regular settings file")),
            Ok(_) => {
                let old = fs::read_to_string(path)?;
                if old == text { return Ok(()); }
                if !valid_snapshot(&old) {
                    return Err(io::Error::other("unreadable settings; original retained"));
                }
                // Raw, editable snapshot; the CLI's checksummed .bak stays separate.
                replace_settings(&path.with_extension("previous"), &old)?;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        replace_settings(path, &text)
    }
}

fn valid_snapshot(text: &str) -> bool {
    if text.contains('\0') {
        return false;
    }
    let mut found = false;
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if line.is_empty() || line.starts_with(['#', ';']) {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { return false };
        if key.trim().is_empty() || value.trim().is_empty() {
            return false;
        }
        found = true;
    }
    found
}

fn replace_settings(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::{fs, io::Write, time::SystemTime};
    let stamp = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
    let tmp = path.with_extension(format!("tmp-{}-{}", std::process::id(), stamp.as_nanos()));
    let mut opts = fs::OpenOptions::new();
    #[cfg(unix)] {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut out = opts.write(true).create_new(true).open(&tmp)?;
    let result = out.write_all(text.as_bytes()).and_then(|_| out.sync_all());
    drop(out);
    let result = result.and_then(|_| fs::rename(&tmp, path));
    if result.is_err() { let _ = fs::remove_file(tmp); }
    result
}

/// Mean of the middle 80% of `values`: a few stray taps (a slip, a double
/// press) must not move the result. `None` if there is too little to go on.
pub fn trimmed_mean(values: &mut [f64]) -> Option<f64> {
    if values.len() < 20 {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let cut = values.len() / 10;
    let kept = &values[cut..values.len() - cut];
    Some(kept.iter().sum::<f64>() / kept.len() as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_preserves_previous() {
        use std::{env, fs, process};
        let root = env::temp_dir().join(format!("rsu backup {}", process::id()));
        fs::create_dir(&root).unwrap();
        let path = root.join("config");
        let previous = path.with_extension("previous");
        let old = b"\xef\xbb\xbf# settings\r\n ; note\r\n\r\nformat = 2\r\nsongs = a=b\r\nvolume = 0.25\r\n";
        fs::write(&path, old).unwrap();
        let config = Config::default();
        config.save_to(&path).unwrap();
        config.save_to(&path).unwrap();
        assert_eq!(fs::read(&previous).unwrap(), old);
        for damaged in [
            &b"format = 2\ntruncated garbage"[..],
            b"format = 2\n = value",
            b"format = 2\nvolume =  ",
            b"# only comments\n ; ignored = yes",
            b"\xff\0",
        ] {
            fs::write(&path, damaged).unwrap();
            let result = config.save_to(&path);
            assert_eq!(fs::read(&previous).unwrap(), old);
            assert_eq!(fs::read(&path).unwrap(), damaged);
            assert!(result.is_err());
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn performance_early_wait_round_trip() {
        let c = Config::parse("performance_profile = custom\nperformance_early_wait = true\n");
        let saved = c.render();
        assert!(saved.contains("performance_early_wait = true"));
        let mut p = Config::parse(&saved).performance;
        assert_eq!(p.mask(), 128);
        p.profile = 0;
        assert_eq!(p.mask(), 0);
        p.profile = 3;
        assert_eq!(p.mask(), 128);
        assert_eq!(Config::parse("performance_profile = custom\nperformance_flags = 255").performance.mask(), 127);
    }

    #[test]
    fn performance_reflex_round_trip() {
        for mode in ["on", "boost"] {
            let line = format!("performance_reflex = {mode}");
            let c = Config::parse(&format!("performance_profile = custom\n{line}\n"));
            assert!(c.render().contains(&line));
            assert_eq!(c.performance.reflex_request(false), Some(mode));
            assert_eq!(c.performance.reflex_request(true), None);
            let mut preset = c.performance;
            for profile in 0..3 {
                preset.profile = profile;
                assert_eq!(preset.reflex_request(false), None);
            }
            assert_eq!(Config::parse(&c.render()).performance, c.performance);
        }
        for mode in ["off", "bad", ""] {
            assert_eq!(Config::parse(&format!("performance_reflex = {mode}")).performance, Performance::default());
        }
    }

    #[test]
    fn screen_mode_round_trip() {
        for mode in ["windowed", "borderless", "exclusive"] {
            let line = format!("screen_mode = {mode}");
            assert!(Config::parse(&line).render().lines().any(|s| s == line));
        }
        assert_eq!(Config::parse("screen_mode = invalid").render(), Config::parse("").render());
    }

    #[test]
    fn performance_round_trip() {
        let saved=Config::parse("performance_profile = custom\nperformance_flags = 65\n").render();
        assert!(saved.contains("performance_profile = custom"));
        assert!(saved.contains("performance_flags = 65"));
    }

    #[test]
    fn replay_smooth_trail_defaults_off_and_round_trips() {
        assert!(!Config::default().replay_smooth_trail);
        assert!(!Config::parse("format = 2\n").replay_smooth_trail);
        for enabled in [false, true] {
            let config = Config { replay_smooth_trail: enabled, ..Config::default() };
            assert_eq!(Config::parse(&config.render()).replay_smooth_trail, enabled);
        }
        assert!(Config::parse("replay_smooth_trail = true\n").replay_smooth_trail);
    }

    #[test]
    fn songselect_panel_preferences_default_off_and_round_trip_independently() {
        for defaults in [Config::default(), Config::parse("format = 2\n")] {
            assert!(!defaults.songselect_top);
            assert!(!defaults.songselect_bottom);
        }
        for (top, bottom) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            let text = format!("songselect_top = {top}\nsongselect_bottom = {bottom}\n");
            let rendered = Config::parse(&text).render();
            assert!(rendered.contains(&format!("songselect_top = {top}\n")));
            assert!(rendered.contains(&format!("songselect_bottom = {bottom}\n")));
        }
    }

    #[test]
    fn config_round_trips_and_ignores_junk() {
        let c = Config {
            beatmap_hitsounds: true,
            songs: Some("/home/someone/osu/Songs".into()),
            skin: Some("My Skin - v2".into()),
            player_name: Some("featherine".into()),
            songselect_top: false,
            songselect_bottom: true,
            offset_ms: -7.5,
            music_volume: 0.25,
            effect_volume: 0.75,
            master_volume: 0.6,
            background_dim: 0.9,
            cursor_scale: 2.25,
            replay_smooth_trail: true,
            sort: Some("title".into()),
            group: Some("artist".into()),
            fps_cap: Some(0),
            screen_mode: ScreenMode::default(),
            performance: Performance::default(),
            binds: [30, 31, 32, 0, 33, 1, 14, 78, 74, 57, 68, 0, 0, 0, 110, 59, 60, 64, 65],
            extra: McOsuSettings {
                disable_mousebuttons: true,
                draw_playfield_border: true,
                draw_inputoverlay: true,
                draw_hiterrorbar_ur: true,
                hitresult_draw_300s: false,
                notelock_type: 1,
                drain_type: 3,
                drain_kill: false,
                ..McOsuSettings::default()
            },
        };
        assert_eq!(Config::parse(&c.render()), c);
        // Volumes someone chose stay as chosen, whatever they are; the same
        // numbers in a file from before they could be chosen do not.
        let halves = Config { music_volume: 0.5, effect_volume: 0.5, ..Config::default() };
        assert_eq!(Config::parse(&halves.render()), halves);
        assert_eq!(Config::parse("music_volume = 0.5\neffect_volume = 0.5\n"), Config::default());
        let c = Config::parse("garbage\n# comment = 1\noffset_ms = 12\nunknown = x\nskin =\n");
        assert_eq!(c, Config { offset_ms: 12.0, ..Config::default() });
    }

    /// Deterministic noise, roughly normal (sum of uniforms), in -1..1.
    fn noise(seed: &mut u64) -> f64 {
        (0..6)
            .map(|_| {
                *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                (*seed >> 33) as f64 / (1u64 << 31) as f64
            })
            .sum::<f64>()
            / 3.0
            - 1.0
    }

    #[test]
    fn calibration_recovers_a_bias_despite_stray_taps() {
        // A player 12 ms late with 15 ms of scatter; one tap in twenty is a
        // slip 150 ms off. What matters is how close repeated calibrations
        // land to the truth.
        let mut worst = 0.0f64;
        for run in 0..50u64 {
            let mut seed = run * 977 + 5;
            let mut taps: Vec<f64> = (0..60)
                .map(|i| {
                    let slip = if i % 20 == 7 { 150.0 * noise(&mut seed).signum() } else { 0.0 };
                    12.0 + 15.0 * noise(&mut seed) * 1.7 + slip
                })
                .collect();
            let plain = taps.iter().sum::<f64>() / taps.len() as f64;
            let robust = trimmed_mean(&mut taps).unwrap();
            worst = worst.max((robust - 12.0).abs());
            // The slips alone can pull a plain mean by 7.5 ms.
            assert!((robust - 12.0).abs() <= (plain - 12.0).abs() + 1.5, "run {run}: {robust} vs {plain}");
        }
        // 60 taps with ~15 ms of scatter cannot do better than about
        // 15 / sqrt(60) = 2 ms; three times that is the bound here.
        assert!(worst < 6.0, "worst calibration error {worst} ms");
        assert_eq!(trimmed_mean(&mut [1.0; 19]), None);
    }
}
