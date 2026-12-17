//! The options: a panel that slides in from the left, as in McOsu, with
//! category tabs, live search, and everything that can be changed while the
//! program runs.

use crate::text::StackStr;
use crate::ui::{self, Input, Metrics, Rect, Scroll};
use rsu_gfx::Batch;
use std::fmt::Write;
use std::path::PathBuf;

/// The settings the panel changes directly. Whoever shows the panel
/// compares before and after and acts on the difference.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tunables {
    /// Applies to music and effects alike; the wheel changes this one.
    pub master: f32,
    pub music: f32,
    pub effects: f32,
    pub offset_ms: f32,
    /// How much of the beatmap's background is taken away during play.
    pub dim: f32,
    /// Cursor size, a multiple of the skin image's size (McOsu: 1.5).
    pub cursor_scale: f32,
    pub replay_smooth_trail: bool,
    pub songselect_top: bool,
    pub songselect_bottom: bool,
    /// Frames per second for the modes that do not wait for the display;
    /// 0 is no limit.
    pub fps_cap: u32,
    pub screen_mode: crate::config::ScreenMode,
    pub performance: crate::config::Performance,
    pub beatmap_hitsounds: bool,
    pub show_overlay: bool,
    /// Keys and buttons, in the order of `binds::ACTIONS`.
    pub binds: crate::binds::Binds,
    /// Extended McOsu settings.
    pub extra: crate::config::McOsuSettings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionsAction {
    None,
    Close,
    NextPresentMode,
    ApplySongs,
    /// Use the skin with this index in `Options::skins`.
    Skin(usize),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Category {
    #[default]
    All,
    General,
    Graphics,
    Audio,
    Input,
    Skin,
    Gameplay,
    Hud,
    Keys,
}

impl Category {
    pub const ALL: [Category; 9] = [
        Category::All,
        Category::General,
        Category::Graphics,
        Category::Audio,
        Category::Input,
        Category::Skin,
        Category::Gameplay,
        Category::Hud,
        Category::Keys,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Category::All => "All",
            Category::General => "General",
            Category::Graphics => "Graphics",
            Category::Audio => "Audio",
            Category::Input => "Input",
            Category::Skin => "Skin",
            Category::Gameplay => "Gameplay",
            Category::Hud => "HUD",
            Category::Keys => "Keys",
        }
    }
}

pub const CURSOR_SCALE_MIN: f32 = 0.1;
pub const CURSOR_SCALE_MAX: f32 = 3.0;

pub const FPS_CAPS: [u32; 7] = [240, 360, 480, 720, 1000, 2000, 0];

const SLIDER_FPS: usize = 0;
const SLIDER_MUSIC: usize = 1;
const SLIDER_EFFECTS: usize = 2;
const SLIDER_OFFSET: usize = 3;
const SLIDER_DIM: usize = 4;
const SLIDER_MASTER: usize = 5;
const SLIDER_CURSOR: usize = 6;
const SLIDER_LETTERBOX_X: usize = 7;
const SLIDER_LETTERBOX_Y: usize = 8;
const SLIDER_UI_SCALE: usize = 9;
const SLIDER_MASTER_INACTIVE: usize = 10;
const SLIDER_MOUSE_SENS: usize = 11;
const SLIDER_NUMBER_SCALE: usize = 12;
const SLIDER_HITRESULT_SCALE: usize = 13;
const SLIDER_SLIDER_BORDER: usize = 14;
const SLIDER_SLIDER_ALPHA: usize = 15;
const SLIDER_SLIDER_BODY_ALPHA: usize = 16;
const SLIDER_PLAYFIELD_BORDER: usize = 17;
const SLIDER_HUD_SCALE: usize = 18;
const SLIDER_HUD_SCORE: usize = 19;
const SLIDER_HUD_COMBO: usize = 20;
const SLIDER_HUD_ACC: usize = 21;
const SLIDER_HUD_HITERROR: usize = 22;
const SLIDER_HUD_PROGRESS: usize = 23;
const SLIDER_HUD_SCOREBAR: usize = 24;
const SLIDER_HUD_INPUT: usize = 25;

pub struct Options {
    shown: f32,
    scroll: Scroll,
    /// The slider being dragged.
    grabbed: Option<usize>,
    /// Installed skins by name; the first entry is rsu's own look.
    pub skins: Vec<(String, Option<PathBuf>)>,
    pub skin: usize,
    skins_open: bool,
    /// The list was just opened and may have to be scrolled into view.
    reveal: bool,
    skin_scroll: Scroll,
    /// Shown, editable here.
    pub songs: String,
    editing_songs: bool,
    songs_before_edit: String,
    /// Player name shown in scores and saved in replays.
    pub player_name: String,
    editing_player_name: bool,
    player_name_before_edit: String,
    /// Active category filter pill.
    pub category: Category,
    /// Live search query filtering settings by label substring.
    pub search: String,
    editing_search: bool,
    /// Status message from the last Steam McOsu import attempt, for UI display.
    import_status: Option<String>,
    /// Pending import status for the caller to consume via `take_imported_mcosu`.
    imported_mcosu: Option<String>,
    /// Set when the user clicks "Edit Song Select Layout"; consumed via `take_edit_layout`.
    edit_layout_requested: bool,
    pub present: &'static str,
    content: f32,
    /// The key binding waiting for a key, if any.
    capture: Option<usize>,
}

impl Options {
    pub fn new(skins: Vec<(String, Option<PathBuf>)>, skin: usize, songs: String, present: &'static str) -> Options {
        Options {
            shown: 0.0,
            scroll: Scroll::default(),
            grabbed: None,
            skins,
            skin,
            skins_open: false,
            reveal: false,
            skin_scroll: Scroll::default(),
            songs,
            editing_songs: false,
            songs_before_edit: String::new(),
            player_name: String::new(),
            editing_player_name: false,
            player_name_before_edit: String::new(),
            category: Category::All,
            search: String::new(),
            editing_search: false,
            import_status: None,
            imported_mcosu: None,
            edit_layout_requested: false,
            present,
            content: 0.0,
            capture: None,
        }
    }

    pub fn set_player_name(&mut self, name: String) {
        self.player_name = name;
    }

    pub fn take_imported_mcosu(&mut self) -> Option<String> {
        self.imported_mcosu.take()
    }

    pub fn take_edit_layout(&mut self) -> bool {
        std::mem::take(&mut self.edit_layout_requested)
    }

    fn panel(&self, m: &Metrics) -> Rect {
        let w = (m.w * 0.36).max(m.px(640.0)).min(m.w);
        Rect::new(-w * (1.0 - self.shown), 0.0, w, m.h)
    }

    fn header_height(m: &Metrics) -> f32 {
        m.px(16.0) + m.px(36.0) + m.px(8.0) + m.px(36.0) + m.px(8.0) + m.px(30.0) + m.px(6.0) + m.px(30.0) + m.px(12.0)
    }

    /// Import settings from Steam McOsu's `osu.cfg` if present.
    fn import_steam_mcosu(&mut self, t: &mut Tunables) -> bool {
        let Some(home) = std::env::var_os("HOME") else {
            let msg = "HOME environment variable not set".to_string();
            self.import_status = Some(msg.clone());
            self.imported_mcosu = Some(msg);
            return false;
        };
        let path = PathBuf::from(home).join(".local/share/Steam/steamapps/common/McOsu/cfg/osu.cfg");
        let text = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(_) => {
                let msg = "McOsu osu.cfg not found".to_string();
                self.import_status = Some(msg.clone());
                self.imported_mcosu = Some(msg);
                return false;
            }
        };
        let count = parse_mcosu_cfg(&text, t, &mut self.player_name);
        let mut songs_changed = false;
        if let Some(songs_path) = parse_mcosu_songs_folder(&text) {
            if !songs_path.is_empty() && songs_path != self.songs {
                self.songs = songs_path;
                songs_changed = true;
            }
        }
        let msg = format!("Imported {count} settings from McOsu");
        self.import_status = Some(msg.clone());
        self.imported_mcosu = Some(msg);
        songs_changed
    }

    /// One frame: act on the input and draw.
    pub fn frame(&mut self, batch: &mut Batch, input: &Input, m: &Metrics, t: &mut Tunables) -> OptionsAction {
        ui::approach(&mut self.shown, 1.0, input.dt, 0.25);
        let panel = self.panel(m);
        let mut action = OptionsAction::None;
        batch.rect(0.0, 0.0, m.w, m.h, [0, 0, 0, (110.0 * self.shown) as u8]);
        batch.rect(panel.x, 0.0, panel.w, m.h, [12, 12, 16, 242]);
        batch.rect(panel.x + panel.w, 0.0, m.px(2.0), m.h, [255, 255, 255, 60]);

        let px = m.px(ui::FONT_DEFAULT) * 1.1;
        let row_h = m.px(46.0);
        let pad = m.px(28.0);
        let header_h = Self::header_height(m);
        let footer_h = m.px(84.0);
        let (x, w) = (panel.x + pad, panel.w - 2.0 * pad);
        let body_bottom = m.h - footer_h;
        let body = Rect::new(panel.x, header_h, panel.w, (body_bottom - header_h).max(0.0));

        // Compute header widget rects upfront so clicks in header are handled
        // cleanly and don't leak into the scrollable body underneath.
        let title_y = m.px(16.0);
        let search_y = title_y + m.px(36.0) + m.px(8.0);
        let search_h = m.px(36.0);
        let clear_w = if self.search.is_empty() { 0.0 } else { m.px(36.0) };
        let search_box = Rect::new(x, search_y, w - clear_w, search_h);
        let search_clear = Rect::new(x + w - clear_w, search_y, clear_w, search_h);
        let pills_y1 = search_y + search_h + m.px(8.0);
        let pill_h = m.px(30.0);
        let pill_gap = m.px(6.0);
        let pills_y2 = pills_y1 + pill_h + pill_gap;

        let pill_rect = |idx: usize| -> Rect {
            if idx < 5 {
                let pw = (w - 4.0 * pill_gap) / 5.0;
                Rect::new(x + idx as f32 * (pw + pill_gap), pills_y1, pw, pill_h)
            } else {
                let c = idx - 5;
                let pw = (w - 3.0 * pill_gap) / 4.0;
                Rect::new(x + c as f32 * (pw + pill_gap), pills_y2, pw, pill_h)
            }
        };

        let capturing = self.capture.is_some();
        let was_editing_any = self.editing_songs || self.editing_player_name || self.editing_search;

        // Handle header clicks before body interaction.
        if input.pressed {
            if clear_w > 0.0 && input.over(search_clear) {
                self.search.clear();
                self.editing_search = false;
                self.scroll = Scroll::default();
            } else if input.over(search_box) {
                self.editing_search = true;
                self.editing_songs = false;
                self.editing_player_name = false;
                self.capture = None;
            } else {
                if self.editing_search {
                    self.editing_search = false;
                }
                for (idx, &cat) in Category::ALL.iter().enumerate() {
                    if input.over(pill_rect(idx)) {
                        if self.category != cat {
                            self.category = cat;
                            self.scroll = Scroll::default();
                            self.skins_open = false;
                        }
                        break;
                    }
                }
            }
        }

        // Handle search bar keyboard input.
        if self.editing_search {
            if input.key(ui::KEY_ESC) {
                self.search.clear();
                self.editing_search = false;
                self.scroll = Scroll::default();
            } else if input.key(ui::KEY_ENTER) {
                self.editing_search = false;
            } else {
                let mut changed = false;
                for &key in input.keys {
                    if key == ui::KEY_BACKSPACE && self.search.pop().is_some() {
                        changed = true;
                    }
                }
                for c in input.text.chars().filter(|c| !c.is_control()) {
                    self.search.push(c);
                    changed = true;
                }
                if changed {
                    self.scroll = Scroll::default();
                }
            }
        }

        // The list of skins, while open, has the wheel to itself.
        let mut list_input = *input;
        if self.skins_open {
            list_input.scroll = 0.0;
        }
        let over_widget = self.grabbed.is_some();
        let drag_area = if over_widget { Rect::default() } else { body };
        self.scroll.update(&list_input, drag_area, self.content, body.h, row_h * 1.5, m.px(12.0));
        if !input.down {
            self.grabbed = None;
        }

        // A binding waits for the next key: Esc leaves it as it is, Backspace
        // takes it away, anything else becomes it (and leaves any other
        // action that had it).
        if let Some(i) = self.capture {
            for &code in input.keys {
                if code == ui::KEY_ESC {
                    self.capture = None;
                } else if code == ui::KEY_BACKSPACE {
                    t.binds[i] = 0;
                    self.capture = None;
                } else if crate::binds::bindable(code) {
                    for other in t.binds.iter_mut().filter(|c| **c == code) {
                        *other = 0;
                    }
                    t.binds[i] = code;
                    self.capture = None;
                } else {
                    continue;
                }
                break;
            }
        }

        let top = header_h + m.px(10.0) - self.scroll.pos;
        let mut y = top;
        let mut line = StackStr::<200>::new();
        // A click counts only where the row can be seen inside the scroll body.
        let live = |r: Rect| r.y + r.h > header_h && r.y < body_bottom;
        let visible = |y_pos: f32, h: f32| y_pos + h > header_h && y_pos < body_bottom;
        let in_body = input.y >= header_h && input.y < body_bottom;
        let click_live = |r: Rect| in_body && input.clicked(r) && live(r);

        let query = self.search.trim().to_lowercase();
        let active_cat = self.category;
        let matches = |cat: Category, label: &str| -> bool {
            matches_filter(cat, active_cat, &query, label)
        };

        let draw_heading = |batch: &mut Batch, y: &mut f32, name: &str| {
            *y += row_h * 0.4;
            let big = px * 1.4;
            let h_total = ui::cap(big) * 1.5 + row_h * 0.35;
            if visible(*y, h_total) {
                ui::text(batch, x, *y, big, [0, 190, 255, 255], name);
                batch.rect(x, *y + ui::cap(big) * 1.5, w, m.px(2.0), [0, 190, 255, 120]);
            }
            *y += h_total;
        };
        let centre_y = |y: f32| y + (row_h - ui::cap(px)) * 0.5;
        // While the list of skins is open, a press belongs to it.
        let list_open = self.skins_open;

        // A slider with its name on the left and its value on the right.
        let slider_row = |batch: &mut Batch,
                          y: &mut f32,
                          index: usize,
                          grabbed: &mut Option<usize>,
                          name: &str,
                          shown: &str,
                          value: f32|
         -> Option<f32> {
            let label_w = w * 0.42;
            let value_w = w * 0.18;
            let r = Rect::new(x + label_w, *y + row_h * 0.15, w - label_w - value_w, row_h * 0.7);
            if in_body && input.pressed && input.over(r) && live(r) && !list_open {
                *grabbed = Some(index);
            }
            let out = if visible(*y, row_h) || *grabbed == Some(index) {
                if visible(*y, row_h) {
                    ui::text(batch, x, centre_y(*y), px, ui::WHITE, ui::fit(px, name, label_w - m.px(8.0)));
                    ui::text(batch, r.x + r.w + m.px(12.0), centre_y(*y), px, [200, 200, 200, 255], shown);
                }
                ui::slider(batch, input, r, value, *grabbed == Some(index))
            } else {
                None
            };
            *y += row_h;
            out
        };

        let checkbox_row = |batch: &mut Batch, y: &mut f32, value: &mut bool, label: &str| {
            let r = Rect::new(x, *y, w, row_h);
            if visible(*y, row_h) {
                ui::checkbox(batch, input, r, *value, ui::fit(px, label, w - row_h * 1.2), px);
            }
            if click_live(r) && !list_open {
                *value = !*value;
            }
            *y += row_h;
        };

        // --- GENERAL ---
        {
            let mut started = false;
            let mut ensure_head = |batch: &mut Batch, y: &mut f32| {
                if !started {
                    draw_heading(batch, y, "General");
                    started = true;
                }
            };

            if matches(Category::General, "osu! Songs folder") {
                ensure_head(batch, &mut y);
                if visible(y, row_h) {
                    ui::text(batch, x, centre_y(y), px, ui::WHITE, "osu! Songs folder:");
                }
                y += row_h;
                let field = Rect::new(x, y + row_h * 0.1, w, row_h * 0.8);
                if click_live(field) && !list_open && !self.editing_songs {
                    self.songs_before_edit = self.songs.clone();
                    self.editing_songs = true;
                    self.editing_player_name = false;
                } else if input.pressed && !input.over(field) && self.editing_songs {
                    self.editing_songs = false;
                }
                if self.editing_songs {
                    if input.key(ui::KEY_ESC) {
                        self.songs.clone_from(&self.songs_before_edit);
                        self.editing_songs = false;
                    } else if input.key(ui::KEY_ENTER) {
                        self.editing_songs = false;
                        action = OptionsAction::ApplySongs;
                    } else {
                        for key in input.keys {
                            if *key == ui::KEY_BACKSPACE {
                                self.songs.pop();
                            }
                        }
                        self.songs.extend(input.text.chars().filter(|c| !c.is_control()));
                    }
                }
                if visible(y, row_h) {
                    let shown = if self.songs.is_empty() { "Click to enter a path" } else { &self.songs };
                    let mut start = 0;
                    while ui::text_width(px, &shown[start..]) > w - m.px(28.0) {
                        match shown[start..].chars().next() {
                            Some(c) => start += c.len_utf8(),
                            None => break,
                        }
                    }
                    ui::button(
                        batch,
                        field,
                        if self.editing_songs { [70, 95, 120] } else { [50, 60, 80] },
                        &shown[start..],
                        px,
                        in_body && input.over(field),
                    );
                }
                y += row_h;
                if visible(y, row_h) {
                    ui::text(
                        batch,
                        x,
                        centre_y(y),
                        px * 0.85,
                        [160, 160, 170, 255],
                        "Click to edit, Enter to apply, Esc to cancel.",
                    );
                }
                y += row_h;
            }

            if matches(Category::General, "Player name") {
                ensure_head(batch, &mut y);
                if visible(y, row_h) {
                    ui::text(batch, x, centre_y(y), px, ui::WHITE, "Player name:");
                }
                y += row_h;
                let field = Rect::new(x, y + row_h * 0.1, w, row_h * 0.8);
                if click_live(field) && !list_open && !self.editing_player_name {
                    self.player_name_before_edit = self.player_name.clone();
                    self.editing_player_name = true;
                    self.editing_songs = false;
                } else if input.pressed && !input.over(field) && self.editing_player_name {
                    self.editing_player_name = false;
                }
                if self.editing_player_name {
                    if input.key(ui::KEY_ESC) {
                        self.player_name.clone_from(&self.player_name_before_edit);
                        self.editing_player_name = false;
                    } else if input.key(ui::KEY_ENTER) {
                        self.editing_player_name = false;
                    } else {
                        for key in input.keys {
                            if *key == ui::KEY_BACKSPACE {
                                self.player_name.pop();
                            }
                        }
                        self.player_name.extend(input.text.chars().filter(|c| !c.is_control()));
                    }
                }
                if visible(y, row_h) {
                    let shown = if self.player_name.is_empty() { "Click to enter player name" } else { &self.player_name };
                    ui::button(
                        batch,
                        field,
                        if self.editing_player_name { [70, 95, 120] } else { [50, 60, 80] },
                        shown,
                        px,
                        in_body && input.over(field),
                    );
                }
                y += row_h;
            }

            if matches(Category::General, "Import from Steam McOsu (osu.cfg)") {
                ensure_head(batch, &mut y);
                let r = Rect::new(x, y + row_h * 0.1, w, row_h * 0.8);
                if visible(y, row_h) {
                    ui::button(batch, r, [45, 90, 120], "Import from Steam McOsu (osu.cfg)", px, in_body && input.over(r));
                }
                if click_live(r) && !list_open {
                    if self.import_steam_mcosu(t) {
                        action = OptionsAction::ApplySongs;
                    }
                }
                y += row_h;
                if let Some(status) = &self.import_status {
                    if visible(y, row_h * 0.7) {
                        ui::text(batch, x, y + m.px(4.0), px * 0.85, [120, 220, 255, 255], ui::fit(px * 0.85, status, w));
                    }
                    y += row_h * 0.7;
                }
            }

            for (value, label) in [
                (&mut t.extra.pause_on_focus_loss, "Pause on focus loss"),
                (&mut t.extra.import_stable_scores, "Import osu!stable scores"),
                (&mut t.extra.import_stable_collections, "Import osu!stable collections"),
                (&mut t.extra.use_osu_db, "Use osu!.db"),
            ] {
                if matches(Category::General, label) {
                    ensure_head(batch, &mut y);
                    checkbox_row(batch, &mut y, value, label);
                }
            }
        }

        // --- GRAPHICS ---
        {
            let mut started = false;
            let mut ensure_head = |batch: &mut Batch, y: &mut f32| {
                if !started {
                    draw_heading(batch, y, "Graphics");
                    started = true;
                }
            };

            #[cfg(any(windows, test))]
            {
                use crate::config::Performance;
                if matches(Category::Graphics, "Performance profile (restart)") {
                    ensure_head(batch, &mut y);
                    let r = Rect::new(x, y + row_h * 0.1, w, row_h * 0.8);
                    line.clear();
                    let _ = write!(line, "Profile: {} (restart)", Performance::NAMES[t.performance.profile as usize]);
                    if visible(y, row_h) {
                        ui::button(batch, r, [50, 60, 80], line.as_str(), px, in_body && input.over(r));
                    }
                    if click_live(r) && !list_open {
                        t.performance.profile = (t.performance.profile + 1) % 4;
                    }
                    y += row_h;
                }
                if t.performance.profile == 3 {
                    for (i, (label, _)) in Performance::OPTIONS.iter().enumerate() {
                        if !matches(Category::Graphics, label) { continue; }
                        ensure_head(batch, &mut y);
                        let mask = 1 << i;
                        let mut on = t.performance.flags & mask != 0;
                        checkbox_row(batch, &mut y, &mut on, label);
                        if on {
                            t.performance.flags |= mask;
                            if i == 1 { t.performance.flags |= 1; }
                        } else {
                            t.performance.flags &= !mask;
                            if i == 0 { t.performance.flags &= !2; }
                        }
                    }
                    if matches(Category::Graphics, "NVIDIA Reflex (restart)") {
                        ensure_head(batch, &mut y);
                        let r = Rect::new(x, y + row_h * 0.1, w, row_h * 0.8);
                        if click_live(r) && !list_open {
                            t.performance.reflex = t.performance.reflex.next();
                        }
                        if visible(y, row_h) {
                            line.clear();
                            let _ = write!(line, "NVIDIA Reflex: {} (restart)", t.performance.reflex.label());
                            ui::button(batch, r, [50, 60, 80], line.as_str(), px, in_body && input.over(r));
                        }
                        y += row_h;
                    }
                }
            }
            #[cfg(any(windows, test))]
            if matches(Category::Graphics, "Screen mode fullscreen windowed borderless exclusive") {
                ensure_head(batch, &mut y);
                let r = Rect::new(x, y + row_h * 0.1, w, row_h * 0.8);
                if click_live(r) && !list_open {
                    t.screen_mode = t.screen_mode.next();
                }
                if visible(y, row_h) {
                    line.clear();
                    let _ = write!(line, "Screen: {} (restart)", t.screen_mode.label());
                    ui::button(batch, r, [50, 60, 80], line.as_str(), px, in_body && input.over(r));
                }
                y += row_h;
            }
            if matches(Category::Graphics, "Present mode") {
                ensure_head(batch, &mut y);
                let r = Rect::new(x, y + row_h * 0.1, w, row_h * 0.8);
                line.clear();
                let _ = write!(line, "Present mode: {}", self.present);
                if visible(y, row_h) {
                    ui::button(batch, r, [50, 60, 80], line.as_str(), px, in_body && input.over(r));
                }
                if click_live(r) && !list_open {
                    action = OptionsAction::NextPresentMode;
                }
                y += row_h;
            }

            if matches(Category::Graphics, "FPS limiter") {
                ensure_head(batch, &mut y);
                line.clear();
                match t.fps_cap {
                    0 => {
                        let _ = write!(line, "unlimited");
                    }
                    n => {
                        let _ = write!(line, "{n}");
                    }
                }
                let steps = (FPS_CAPS.len() - 1) as f32;
                let at = FPS_CAPS.iter().position(|&c| c == t.fps_cap).unwrap_or(4) as f32 / steps;
                if let Some(v) = slider_row(batch, &mut y, SLIDER_FPS, &mut self.grabbed, "FPS limiter", line.as_str(), at) {
                    t.fps_cap = FPS_CAPS[(v * steps).round() as usize];
                }
            }

            if matches(Category::Graphics, "Show FPS counter") {
                ensure_head(batch, &mut y);
                checkbox_row(batch, &mut y, &mut t.extra.draw_fps, "Show FPS counter");
            }
            if matches(Category::Graphics, "Show measurements (F9)") {
                ensure_head(batch, &mut y);
                checkbox_row(batch, &mut y, &mut t.show_overlay, "Show measurements (F9)");
            }
            if matches(Category::Graphics, "Letterboxing") {
                ensure_head(batch, &mut y);
                checkbox_row(batch, &mut y, &mut t.extra.letterboxing, "Letterboxing");
            }
            if matches(Category::Graphics, "Letterboxing offset X") {
                ensure_head(batch, &mut y);
                line.clear();
                let _ = write!(line, "{:+.2}", t.extra.letterboxing_offset_x);
                let at = (t.extra.letterboxing_offset_x + 1.0) * 0.5;
                if let Some(v) = slider_row(batch, &mut y, SLIDER_LETTERBOX_X, &mut self.grabbed, "Letterboxing offset X", line.as_str(), at) {
                    t.extra.letterboxing_offset_x = ((v * 2.0 - 1.0) * 100.0).round() / 100.0;
                }
            }
            if matches(Category::Graphics, "Letterboxing offset Y") {
                ensure_head(batch, &mut y);
                line.clear();
                let _ = write!(line, "{:+.2}", t.extra.letterboxing_offset_y);
                let at = (t.extra.letterboxing_offset_y + 1.0) * 0.5;
                if let Some(v) = slider_row(batch, &mut y, SLIDER_LETTERBOX_Y, &mut self.grabbed, "Letterboxing offset Y", line.as_str(), at) {
                    t.extra.letterboxing_offset_y = ((v * 2.0 - 1.0) * 100.0).round() / 100.0;
                }
            }
            if matches(Category::Graphics, "UI scale") {
                ensure_head(batch, &mut y);
                line.clear();
                let _ = write!(line, "{:.2}x", t.extra.ui_scale);
                let at = (t.extra.ui_scale - 0.5) / 1.5;
                if let Some(v) = slider_row(batch, &mut y, SLIDER_UI_SCALE, &mut self.grabbed, "UI scale", line.as_str(), at) {
                    t.extra.ui_scale = ((0.5 + v * 1.5) * 20.0).round() / 20.0;
                }
            }
            if matches(Category::Graphics, "Snaking sliders") {
                ensure_head(batch, &mut y);
                checkbox_row(batch, &mut y, &mut t.extra.snaking_sliders, "Snaking sliders");
            }
            if matches(Category::Graphics, "Slider shrink") {
                ensure_head(batch, &mut y);
                checkbox_row(batch, &mut y, &mut t.extra.slider_shrink, "Slider shrink");
            }
        }

        // --- AUDIO ---
        {
            let mut started = false;
            let mut ensure_head = |batch: &mut Batch, y: &mut f32| {
                if !started {
                    draw_heading(batch, y, "Audio");
                    started = true;
                }
            };

            if matches(Category::Audio, "Master") {
                ensure_head(batch, &mut y);
                line.clear();
                let _ = write!(line, "{:.0}%", t.master * 100.0);
                if let Some(v) = slider_row(batch, &mut y, SLIDER_MASTER, &mut self.grabbed, "Master", line.as_str(), t.master) {
                    t.master = (v * 100.0).round() / 100.0;
                }
            }
            if matches(Category::Audio, "Master (inactive window)") {
                ensure_head(batch, &mut y);
                line.clear();
                let _ = write!(line, "{:.0}%", t.extra.master_inactive * 100.0);
                if let Some(v) = slider_row(
                    batch,
                    &mut y,
                    SLIDER_MASTER_INACTIVE,
                    &mut self.grabbed,
                    "Master (inactive window)",
                    line.as_str(),
                    t.extra.master_inactive,
                ) {
                    t.extra.master_inactive = (v * 100.0).round() / 100.0;
                }
            }
            if matches(Category::Audio, "Music") {
                ensure_head(batch, &mut y);
                line.clear();
                let _ = write!(line, "{:.0}%", t.music * 100.0);
                if let Some(v) = slider_row(batch, &mut y, SLIDER_MUSIC, &mut self.grabbed, "Music", line.as_str(), t.music) {
                    t.music = (v * 100.0).round() / 100.0;
                }
            }
            if matches(Category::Audio, "Effects") {
                ensure_head(batch, &mut y);
                line.clear();
                let _ = write!(line, "{:.0}%", t.effects * 100.0);
                if let Some(v) = slider_row(batch, &mut y, SLIDER_EFFECTS, &mut self.grabbed, "Effects", line.as_str(), t.effects) {
                    t.effects = (v * 100.0).round() / 100.0;
                }
            }
            if matches(Category::Audio, "Universal offset") {
                ensure_head(batch, &mut y);
                line.clear();
                let _ = write!(line, "{:+.0} ms", t.offset_ms);
                let at = (t.offset_ms + 150.0) / 300.0;
                if let Some(v) = slider_row(batch, &mut y, SLIDER_OFFSET, &mut self.grabbed, "Universal offset", line.as_str(), at) {
                    t.offset_ms = (v * 300.0 - 150.0).round();
                }
            }
            if matches(Category::Audio, "Beatmap hit sounds") {
                ensure_head(batch, &mut y);
                checkbox_row(batch, &mut y, &mut t.beatmap_hitsounds, "Beatmap hit sounds (as osu! plays them)");
            }
            if matches(Category::Audio, "Live mods in song preview") {
                ensure_head(batch, &mut y);
                checkbox_row(batch, &mut y, &mut t.extra.beatmap_preview_mods_live, "Live mods in song preview");
            }
            if matches(Category::Audio, "Ignore beatmap sample volume") {
                ensure_head(batch, &mut y);
                checkbox_row(batch, &mut y, &mut t.extra.ignore_beatmap_sample_volume, "Ignore beatmap sample volume");
            }
        }

        // --- INPUT ---
        {
            let mut started = false;
            let mut ensure_head = |batch: &mut Batch, y: &mut f32| {
                if !started {
                    draw_heading(batch, y, "Input");
                    started = true;
                }
            };

            if matches(Category::Input, "Mouse sensitivity") {
                ensure_head(batch, &mut y);
                line.clear();
                let _ = write!(line, "{:.2}x", t.extra.mouse_sensitivity);
                let at = (t.extra.mouse_sensitivity - 0.1) / 5.9;
                if let Some(v) = slider_row(batch, &mut y, SLIDER_MOUSE_SENS, &mut self.grabbed, "Mouse sensitivity", line.as_str(), at) {
                    t.extra.mouse_sensitivity = ((0.1 + v * 5.9) * 20.0).round() / 20.0;
                }
            }
            for (value, label) in [
                (&mut t.extra.disable_mousebuttons, "Disable mouse buttons"),
                (&mut t.extra.disable_mousewheel, "Disable mouse wheel"),
                (&mut t.extra.confine_cursor_fullscreen, "Confine cursor (fullscreen)"),
                (&mut t.extra.confine_cursor_windowed, "Confine cursor (windowed)"),
                (&mut t.extra.draw_cursor_ripples, "Draw cursor ripples"),
            ] {
                if matches(Category::Input, label) {
                    ensure_head(batch, &mut y);
                    checkbox_row(batch, &mut y, value, label);
                }
            }
        }

        // --- SKIN ---
        {
            let mut started = false;
            let mut ensure_head = |batch: &mut Batch, y: &mut f32| {
                if !started {
                    draw_heading(batch, y, "Skin");
                    started = true;
                }
            };

            if matches(Category::Skin, "Skin") {
                ensure_head(batch, &mut y);
                let r = Rect::new(x, y + row_h * 0.1, w, row_h * 0.8);
                line.clear();
                let _ = write!(line, "Skin: {}", self.skins.get(self.skin).map_or("?", |s| s.0.as_str()));
                if visible(y, row_h) {
                    ui::button(batch, r, [50, 60, 80], line.as_str(), px, in_body && input.over(r));
                }
                let toggled = click_live(r);
                y += row_h;
                if self.skins_open {
                    // The list opens in place and scrolls by itself.
                    let shown = self.skins.len().min(9) as f32;
                    let item_h = row_h * 0.8;
                    let list = Rect::new(x, y, w, shown * item_h);
                    if std::mem::take(&mut self.reveal) {
                        self.scroll.by((list.y + list.h + row_h * 0.5 - body_bottom).max(0.0));
                    }
                    let clicked = self.skin_scroll.update(
                        input,
                        list,
                        self.skins.len() as f32 * item_h,
                        list.h,
                        item_h * 2.0,
                        m.px(12.0),
                    );
                    if visible(list.y, list.h) {
                        batch.rrect(list.x, list.y, list.w, list.h, m.px(4.0), [28, 28, 34, 255]);
                        for (i, (name, _)) in self.skins.iter().enumerate() {
                            let iy = list.y + i as f32 * item_h - self.skin_scroll.pos;
                            if iy + item_h * 0.5 < list.y || iy + item_h * 0.6 > list.y + list.h {
                                continue;
                            }
                            let item = Rect::new(list.x, iy, list.w, item_h);
                            let hot = in_body && input.over(item) && input.over(list);
                            if hot {
                                batch.rrect(item.x, item.y, item.w, item.h, m.px(4.0), [255, 255, 255, 30]);
                            }
                            let colour = if i == self.skin { [0, 190, 255, 255] } else { ui::WHITE };
                            ui::text(
                                batch,
                                item.x + m.px(14.0),
                                iy + (item_h - ui::cap(px)) * 0.5,
                                px,
                                colour,
                                ui::fit(px, name, w - m.px(28.0)),
                            );
                            if hot && clicked && live(item) {
                                action = OptionsAction::Skin(i);
                                self.skin = i;
                                self.skins_open = false;
                            }
                        }
                        batch.frame(list.x, list.y, list.w, list.h, m.px(4.0), 1.0, [255, 255, 255, 110]);
                    }
                    y += list.h + row_h * 0.2;
                }
                if toggled {
                    self.skins_open = !self.skins_open;
                    self.reveal = self.skins_open;
                    y += if self.skins_open { self.skins.len().min(9) as f32 * row_h * 0.8 } else { 0.0 };
                }
            }

            for (value, label) in [
                (&mut t.songselect_top, "Show song select top panel"),
                (&mut t.songselect_bottom, "Show song select bottom panel"),
            ] {
                if matches(Category::Skin, label) {
                    ensure_head(batch, &mut y);
                    checkbox_row(batch, &mut y, value, label);
                }
            }

            if matches(Category::Skin, "Edit Song Select Layout") {
                ensure_head(batch, &mut y);
                let r = Rect::new(x, y + row_h * 0.1, w, row_h * 0.8);
                if visible(y, row_h) {
                    ui::button(batch, r, [30, 125, 165], "Edit Song Select Layout", px, in_body && input.over(r));
                }
                if click_live(r) && !list_open {
                    self.edit_layout_requested = true;
                    action = OptionsAction::Close;
                }
                y += row_h;
            }

            if matches(Category::Skin, "Reset Song Select to Classic") {
                ensure_head(batch, &mut y);
                let r = Rect::new(x, y + row_h * 0.1, w, row_h * 0.8);
                if visible(y, row_h) {
                    ui::button(batch, r, [120, 82, 42], "Reset Song Select to Classic", px, in_body && input.over(r));
                }
                if click_live(r) && !list_open {
                    t.extra.layout = crate::config::SongSelectLayout::default();
                    t.songselect_top = false;
                    t.songselect_bottom = false;
                }
                y += row_h;
            }

            if matches(Category::Skin, "Cursor size") {
                ensure_head(batch, &mut y);
                line.clear();
                let _ = write!(line, "{:.2}x", t.cursor_scale);
                let span = CURSOR_SCALE_MAX - CURSOR_SCALE_MIN;
                let at = (t.cursor_scale - CURSOR_SCALE_MIN) / span;
                if let Some(v) = slider_row(batch, &mut y, SLIDER_CURSOR, &mut self.grabbed, "Cursor size", line.as_str(), at) {
                    t.cursor_scale = ((CURSOR_SCALE_MIN + v * span) * 20.0).round() / 20.0;
                }
            }

            for (value, label) in [
                (&mut t.extra.automatic_cursor_size, "Automatic cursor size"),
                (&mut t.extra.draw_cursor_trail, "Draw cursor trail"),
                (&mut t.extra.hide_cursor_during_gameplay, "Hide cursor during gameplay"),
                (&mut t.extra.draw_numbers, "Draw hit circle numbers"),
            ] {
                if matches(Category::Skin, label) {
                    ensure_head(batch, &mut y);
                    checkbox_row(batch, &mut y, value, label);
                }
            }

            if matches(Category::Skin, "Number scale") {
                ensure_head(batch, &mut y);
                line.clear();
                let _ = write!(line, "{:.2}x", t.extra.number_scale);
                let at = (t.extra.number_scale - 0.25) / 2.25;
                if let Some(v) = slider_row(batch, &mut y, SLIDER_NUMBER_SCALE, &mut self.grabbed, "Number scale", line.as_str(), at) {
                    t.extra.number_scale = ((0.25 + v * 2.25) * 20.0).round() / 20.0;
                }
            }

            if matches(Category::Skin, "Draw approach circles") {
                ensure_head(batch, &mut y);
                checkbox_row(batch, &mut y, &mut t.extra.draw_approach_circles, "Draw approach circles");
            }

            if matches(Category::Skin, "Hit result scale") {
                ensure_head(batch, &mut y);
                line.clear();
                let _ = write!(line, "{:.2}x", t.extra.hitresult_scale);
                let at = (t.extra.hitresult_scale - 0.25) / 2.25;
                if let Some(v) = slider_row(batch, &mut y, SLIDER_HITRESULT_SCALE, &mut self.grabbed, "Hit result scale", line.as_str(), at) {
                    t.extra.hitresult_scale = ((0.25 + v * 2.25) * 20.0).round() / 20.0;
                }
            }

            for (value, label) in [
                (&mut t.extra.hitresult_draw_300s, "Draw 300 hit results"),
                (&mut t.extra.draw_followpoints, "Draw follow points"),
            ] {
                if matches(Category::Skin, label) {
                    ensure_head(batch, &mut y);
                    checkbox_row(batch, &mut y, value, label);
                }
            }

            if matches(Category::Skin, "Slider border size") {
                ensure_head(batch, &mut y);
                line.clear();
                let _ = write!(line, "{:.2}x", t.extra.slider_border_size);
                let at = (t.extra.slider_border_size - 0.2) / 2.8;
                if let Some(v) = slider_row(batch, &mut y, SLIDER_SLIDER_BORDER, &mut self.grabbed, "Slider border size", line.as_str(), at) {
                    t.extra.slider_border_size = ((0.2 + v * 2.8) * 20.0).round() / 20.0;
                }
            }
            if matches(Category::Skin, "Slider alpha") {
                ensure_head(batch, &mut y);
                line.clear();
                let _ = write!(line, "{:.0}%", t.extra.slider_alpha * 100.0);
                let at = (t.extra.slider_alpha - 0.1) / 0.9;
                if let Some(v) = slider_row(batch, &mut y, SLIDER_SLIDER_ALPHA, &mut self.grabbed, "Slider alpha", line.as_str(), at) {
                    t.extra.slider_alpha = ((0.1 + v * 0.9) * 100.0).round() / 100.0;
                }
            }
            if matches(Category::Skin, "Slider body alpha") {
                ensure_head(batch, &mut y);
                line.clear();
                let _ = write!(line, "{:.0}%", t.extra.slider_body_alpha * 100.0);
                if let Some(v) = slider_row(
                    batch,
                    &mut y,
                    SLIDER_SLIDER_BODY_ALPHA,
                    &mut self.grabbed,
                    "Slider body alpha",
                    line.as_str(),
                    t.extra.slider_body_alpha,
                ) {
                    t.extra.slider_body_alpha = (v * 100.0).round() / 100.0;
                }
            }

            for (value, label) in [
                (&mut t.extra.slider_draw_endcircle, "Draw slider end circle"),
                (&mut t.extra.slider_ball_tint_combo, "Tint slider ball with combo color"),
                (&mut t.extra.slider_border_tint_combo, "Tint slider border with combo color"),
                (&mut t.extra.ignore_beatmap_combo_colors, "Ignore beatmap combo colors"),
                (&mut t.extra.circle_rainbow, "Rainbow circles"),
                (&mut t.extra.slider_rainbow, "Rainbow sliders"),
            ] {
                if matches(Category::Skin, label) {
                    ensure_head(batch, &mut y);
                    checkbox_row(batch, &mut y, value, label);
                }
            }
        }

        // --- GAMEPLAY ---
        {
            let mut started = false;
            let mut ensure_head = |batch: &mut Batch, y: &mut f32| {
                if !started {
                    draw_heading(batch, y, "Gameplay");
                    started = true;
                }
            };

            if matches(Category::Gameplay, "Background dim") {
                ensure_head(batch, &mut y);
                line.clear();
                let _ = write!(line, "{:.0}%", t.dim * 100.0);
                if let Some(v) = slider_row(batch, &mut y, SLIDER_DIM, &mut self.grabbed, "Background dim", line.as_str(), t.dim) {
                    t.dim = (v * 100.0).round() / 100.0;
                }
            }

            for (value, label) in [
                (&mut t.extra.background_fade_during_breaks, "Fade background during breaks"),
                (&mut t.extra.draw_beatmap_background, "Draw beatmap background"),
                (&mut t.extra.show_approach_circle_on_first_hidden, "Show approach circle on first Hidden object"),
                (&mut t.extra.skip_intro_enabled, "Skip intro"),
                (&mut t.extra.skip_breaks_enabled, "Skip breaks"),
            ] {
                if matches(Category::Gameplay, label) {
                    ensure_head(batch, &mut y);
                    checkbox_row(batch, &mut y, value, label);
                }
            }

            if matches(Category::Gameplay, "Notelock type") {
                ensure_head(batch, &mut y);
                let r = Rect::new(x, y + row_h * 0.1, w, row_h * 0.8);
                let mode = match t.extra.notelock_type {
                    0 => "None",
                    1 => "McOsu",
                    _ => "Stable",
                };
                line.clear();
                let _ = write!(line, "Notelock type: {mode}");
                if visible(y, row_h) {
                    ui::button(batch, r, [50, 60, 80], line.as_str(), px, in_body && input.over(r));
                }
                if click_live(r) && !list_open {
                    t.extra.notelock_type = (t.extra.notelock_type + 1) % 3;
                }
                y += row_h;
            }

            if matches(Category::Gameplay, "HP Drain type") {
                ensure_head(batch, &mut y);
                let r = Rect::new(x, y + row_h * 0.1, w, row_h * 0.8);
                let mode = match t.extra.drain_type {
                    0 => "None",
                    1 => "VR",
                    2 => "Stable",
                    _ => "Lazer",
                };
                line.clear();
                let _ = write!(line, "HP Drain type: {mode}");
                if visible(y, row_h) {
                    ui::button(batch, r, [50, 60, 80], line.as_str(), px, in_body && input.over(r));
                }
                if click_live(r) && !list_open {
                    t.extra.drain_type = (t.extra.drain_type + 1) % 4;
                }
                y += row_h;
            }

            for (value, label) in [
                (&mut t.extra.drain_kill, "HP drain can fail (drain kill)"),
                (&mut t.extra.mod_suddendeath_restart, "Sudden Death auto-restart"),
                (&mut t.extra.mod_hd_slider_fast_fade, "Hidden fast slider fade"),
                (&mut t.replay_smooth_trail, "Force smooth cursor trail on replays"),
                (&mut t.extra.draw_songbrowser_background, "Draw song browser background"),
                (&mut t.extra.draw_menu_background, "Draw menu background"),
                (&mut t.extra.draw_ranking_background, "Draw ranking background"),
                (&mut t.extra.songbrowser_button_anim_x_push, "Song browser X-push animation"),
                (&mut t.extra.songbrowser_button_anim_y_curve, "Song browser Y-curve animation"),
            ] {
                if matches(Category::Gameplay, label) {
                    ensure_head(batch, &mut y);
                    checkbox_row(batch, &mut y, value, label);
                }
            }
        }

        // --- HUD ---
        {
            let mut started = false;
            let mut ensure_head = |batch: &mut Batch, y: &mut f32| {
                if !started {
                    draw_heading(batch, y, "HUD");
                    started = true;
                }
            };

            for (value, label) in [
                (&mut t.extra.draw_hud, "Draw HUD"),
                (&mut t.extra.hud_shift_tab_toggles_everything, "Shift+Tab toggles everything"),
                (&mut t.extra.draw_playfield_border, "Draw playfield border"),
            ] {
                if matches(Category::Hud, label) {
                    ensure_head(batch, &mut y);
                    checkbox_row(batch, &mut y, value, label);
                }
            }

            if matches(Category::Hud, "Playfield border size") {
                ensure_head(batch, &mut y);
                line.clear();
                let _ = write!(line, "{:.0} px", t.extra.playfield_border_size);
                let at = (t.extra.playfield_border_size - 1.0) / 19.0;
                if let Some(v) = slider_row(batch, &mut y, SLIDER_PLAYFIELD_BORDER, &mut self.grabbed, "Playfield border size", line.as_str(), at) {
                    t.extra.playfield_border_size = (1.0 + v * 19.0).round();
                }
            }

            for (value, label) in [
                (&mut t.extra.draw_score, "Draw score"),
                (&mut t.extra.draw_combo, "Draw combo"),
                (&mut t.extra.draw_accuracy, "Draw accuracy"),
                (&mut t.extra.draw_progressbar, "Draw progress bar"),
                (&mut t.extra.draw_hiterrorbar, "Draw hit error bar"),
                (&mut t.extra.draw_hiterrorbar_ur, "Draw UR on hit error bar"),
                (&mut t.extra.hiterrorbar_show_miss_window, "Show miss window on hit error bar"),
                (&mut t.extra.draw_scorebar, "Draw health bar"),
                (&mut t.extra.draw_scorebar_bg, "Draw health bar background"),
                (&mut t.extra.draw_inputoverlay, "Draw key/input overlay"),
                (&mut t.extra.draw_scrubbing_timeline, "Draw scrubbing timeline"),
                (&mut t.extra.draw_scrubbing_timeline_strain_graph, "Draw timeline strain graph"),
            ] {
                if matches(Category::Hud, label) {
                    ensure_head(batch, &mut y);
                    checkbox_row(batch, &mut y, value, label);
                }
            }

            for (id, value, label) in [
                (SLIDER_HUD_SCALE, &mut t.extra.hud_scale, "HUD scale"),
                (SLIDER_HUD_SCORE, &mut t.extra.hud_score_scale, "Score scale"),
                (SLIDER_HUD_COMBO, &mut t.extra.hud_combo_scale, "Combo scale"),
                (SLIDER_HUD_ACC, &mut t.extra.hud_accuracy_scale, "Accuracy scale"),
                (SLIDER_HUD_HITERROR, &mut t.extra.hud_hiterrorbar_scale, "Hit error bar scale"),
                (SLIDER_HUD_PROGRESS, &mut t.extra.hud_progressbar_scale, "Progress bar scale"),
                (SLIDER_HUD_SCOREBAR, &mut t.extra.hud_scorebar_scale, "Health bar scale"),
                (SLIDER_HUD_INPUT, &mut t.extra.hud_inputoverlay_scale, "Input overlay scale"),
            ] {
                if matches(Category::Hud, label) {
                    ensure_head(batch, &mut y);
                    line.clear();
                    let _ = write!(line, "{:.2}x", *value);
                    let at = (*value - 0.25) / 2.25;
                    if let Some(v) = slider_row(batch, &mut y, id, &mut self.grabbed, label, line.as_str(), at) {
                        *value = ((0.25 + v * 2.25) * 20.0).round() / 20.0;
                    }
                }
            }

            for (value, label) in [
                (&mut t.extra.draw_stats_misses, "Live stats: Misses"),
                (&mut t.extra.draw_stats_sliderbreaks, "Live stats: Sliderbreaks"),
                (&mut t.extra.draw_stats_bpm, "Live stats: BPM"),
                (&mut t.extra.draw_stats_ar, "Live stats: AR"),
                (&mut t.extra.draw_stats_cs, "Live stats: CS"),
                (&mut t.extra.draw_stats_od, "Live stats: OD"),
                (&mut t.extra.draw_stats_hp, "Live stats: HP"),
                (&mut t.extra.draw_stats_ur, "Live stats: UR"),
                (&mut t.extra.draw_stats_pp, "Stats: Live PP"),
                (&mut t.extra.draw_stats_perfectpp, "Stats: Perfect PP"),
                (&mut t.extra.draw_stats_totalstars, "Stats: Total Stars"),
            ] {
                if matches(Category::Hud, label) {
                    ensure_head(batch, &mut y);
                    checkbox_row(batch, &mut y, value, label);
                }
            }
        }

        // --- KEYS ---
        {
            let mut started = false;
            let mut ensure_head = |batch: &mut Batch, y: &mut f32| {
                if !started {
                    draw_heading(batch, y, "Keys");
                    started = true;
                }
            };

            for (i, bind_action) in crate::binds::ACTIONS.iter().enumerate() {
                if !matches(Category::Keys, bind_action.label) {
                    continue;
                }
                ensure_head(batch, &mut y);
                let r = Rect::new(x, y + row_h * 0.1, w, row_h * 0.8);
                line.clear();
                let waiting = self.capture == Some(i);
                if waiting {
                    let _ = write!(line, "{}: press a key  (Esc cancels, Backspace clears)", bind_action.label);
                } else {
                    let _ = write!(line, "{}: {}", bind_action.label, crate::binds::name(t.binds[i]).as_str());
                }
                let colour = if waiting { [110, 80, 30] } else { [50, 60, 80] };
                if visible(y, row_h) {
                    ui::button(batch, r, colour, line.as_str(), px, in_body && input.over(r));
                }
                if click_live(r) && !list_open {
                    self.capture = Some(i);
                    self.editing_songs = false;
                    self.editing_player_name = false;
                    self.editing_search = false;
                }
                y += row_h;
            }
        }

        if (y - top) < 1.0 && !query.is_empty() {
            ui::text(batch, x, y + m.px(16.0), px, [150, 155, 170, 255], "No matching settings.");
            y += row_h;
        }

        y += row_h * 0.5;
        self.content = y - top + m.px(24.0);

        // Pinned header drawn over the scroll area so scrolled rows clip cleanly.
        batch.rect(panel.x, 0.0, panel.w, header_h, [12, 12, 16, 255]);
        batch.rect(panel.x, header_h - m.px(2.0), panel.w, m.px(2.0), [255, 255, 255, 40]);

        ui::text(batch, x, title_y, m.px(ui::FONT_TITLE) * 0.45, ui::WHITE, "Options");

        // Search box
        let search_bg = if self.editing_search { [55, 78, 105, 255] } else { [32, 36, 48, 255] };
        let search_border = if self.editing_search { [0, 190, 255, 230] } else { [255, 255, 255, 80] };
        batch.rrect(search_box.x, search_box.y, search_box.w, search_box.h, m.px(4.0), search_bg);
        batch.frame(search_box.x, search_box.y, search_box.w, search_box.h, m.px(4.0), 1.0, search_border);
        let search_px = px * 0.9;
        let (search_text, search_col) = if self.search.is_empty() {
            if self.editing_search {
                ("Type to search... (Esc clears)", [170, 190, 210, 255])
            } else {
                ("Search settings...", [135, 140, 155, 255])
            }
        } else {
            (self.search.as_str(), ui::WHITE)
        };
        ui::text(
            batch,
            search_box.x + m.px(12.0),
            search_box.y + (search_box.h - ui::cap(search_px)) * 0.5,
            search_px,
            search_col,
            ui::fit(search_px, search_text, search_box.w - m.px(24.0)),
        );
        if clear_w > 0.0 {
            ui::button(batch, search_clear, [75, 45, 55], "X", search_px, input.over(search_clear));
        }

        // Category pills
        let pill_px = px * 0.82;
        for (idx, &cat) in Category::ALL.iter().enumerate() {
            let r = pill_rect(idx);
            let active = self.category == cat;
            let colour = if active { [0, 140, 210] } else { [38, 44, 58] };
            ui::button(batch, r, colour, cat.label(), pill_px, input.over(r));
        }

        // The footer covers what scrolls under it.
        batch.rect(panel.x, m.h - footer_h, panel.w, footer_h, [12, 12, 16, 255]);
        batch.rect(panel.x, m.h - footer_h, panel.w, m.px(2.0), [255, 255, 255, 40]);
        let back = Rect::new(x, m.h - footer_h + m.px(16.0), m.px(200.0), footer_h - m.px(32.0));
        ui::button(batch, back, [200, 50, 130], "Back", px * 1.1, input.over(back));
        if input.clicked(back)
            || (input.pressed && input.x > panel.x + panel.w)
            || (input.key(ui::KEY_ESC) && !capturing && !was_editing_any)
        {
            action = OptionsAction::Close;
        }
        action
    }
}

/// Whether a setting with `label` in `category` passes the active category and
/// lowercase search `query` filter.
pub fn matches_filter(category: Category, active: Category, query_lower: &str, label: &str) -> bool {
    if active != Category::All && active != category {
        return false;
    }
    if query_lower.is_empty() {
        return true;
    }
    label.to_lowercase().contains(query_lower)
}

fn parse_cfg_bool(value: &str) -> Option<bool> {
    match value {
        "1" | "true" | "TRUE" | "True" => Some(true),
        "0" | "false" | "FALSE" | "False" => Some(false),
        _ => value.parse::<f32>().ok().filter(|v| v.is_finite()).map(|v| v != 0.0),
    }
}

fn parse_cfg_f32(value: &str, lo: f32, hi: f32) -> Option<f32> {
    value.parse::<f32>().ok().filter(|v| v.is_finite()).map(|v| v.clamp(lo, hi))
}

fn split_mcosu_cvar(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with('#') {
        return None;
    }
    let (key, rest) = trimmed.split_once(|c: char| c.is_ascii_whitespace())?;
    let val = rest.trim();
    let val = val.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(val);
    Some((key, val))
}

/// Extract an osu! Songs folder path from McOsu's `osu.cfg` (`osu_folder` +
/// optional `osu_folder_sub_songs`).
fn parse_mcosu_songs_folder(text: &str) -> Option<String> {
    let mut folder: Option<&str> = None;
    let mut sub: Option<&str> = None;
    for line in text.lines() {
        let Some((key, val)) = split_mcosu_cvar(line) else {
            continue;
        };
        if val.is_empty() {
            continue;
        }
        match key {
            "osu_folder" => folder = Some(val),
            "osu_folder_sub_songs" => sub = Some(val),
            _ => {}
        }
    }
    let base = folder?.trim_end_matches(['/', '\\']);
    if base.is_empty() {
        return None;
    }
    let sub = sub.unwrap_or("Songs").trim_matches(['/', '\\']);
    if base.ends_with(sub) || sub.is_empty() {
        Some(base.to_string())
    } else {
        Some(format!("{base}/{sub}"))
    }
}

/// Parse McOsu's `osu.cfg` cvar lines into `Tunables` and `player_name`.
/// Returns the number of recognized cvars applied.
pub fn parse_mcosu_cfg(text: &str, t: &mut Tunables, player_name: &mut String) -> usize {
    let mut count = 0usize;
    let mut fps_unlimited = false;
    for line in text.lines() {
        let Some((key, val)) = split_mcosu_cvar(line) else {
            continue;
        };
        if val.is_empty() {
            continue;
        }
        let mut applied = true;
        match key {
            "name" => {
                *player_name = val.to_string();
            }
            "osu_volume_master" => {
                if let Some(v) = parse_cfg_f32(val, 0.0, 1.0) {
                    t.master = v;
                } else {
                    applied = false;
                }
            }
            "osu_volume_master_inactive" => {
                if let Some(v) = parse_cfg_f32(val, 0.0, 1.0) {
                    t.extra.master_inactive = v;
                } else {
                    applied = false;
                }
            }
            "osu_volume_music" => {
                if let Some(v) = parse_cfg_f32(val, 0.0, 1.0) {
                    t.music = v;
                } else {
                    applied = false;
                }
            }
            "osu_volume_effects" => {
                if let Some(v) = parse_cfg_f32(val, 0.0, 1.0) {
                    t.effects = v;
                } else {
                    applied = false;
                }
            }
            "osu_universal_offset" => {
                if let Some(v) = parse_cfg_f32(val, -150.0, 150.0) {
                    t.offset_ms = v;
                } else {
                    applied = false;
                }
            }
            "osu_background_dim" => {
                if let Some(v) = parse_cfg_f32(val, 0.0, 1.0) {
                    t.dim = v;
                } else {
                    applied = false;
                }
            }
            "osu_cursor_scale" => {
                if let Some(v) = parse_cfg_f32(val, CURSOR_SCALE_MIN, CURSOR_SCALE_MAX) {
                    t.cursor_scale = v;
                } else {
                    applied = false;
                }
            }
            "fps_max" => {
                if let Ok(v) = val.parse::<u32>() {
                    if !fps_unlimited {
                        t.fps_cap = v;
                    }
                } else if let Ok(v) = val.parse::<f32>() {
                    if v.is_finite() && v >= 0.0 && !fps_unlimited {
                        t.fps_cap = v.round() as u32;
                    } else {
                        applied = false;
                    }
                } else {
                    applied = false;
                }
            }
            "fps_unlimited" => {
                if let Some(b) = parse_cfg_bool(val) {
                    fps_unlimited = b;
                    if b {
                        t.fps_cap = 0;
                    }
                } else {
                    applied = false;
                }
            }
            "osu_pause_on_focus_loss" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.pause_on_focus_loss = b;
                } else {
                    applied = false;
                }
            }
            "osu_scores_import_stable" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.import_stable_scores = b;
                } else {
                    applied = false;
                }
            }
            "osu_collections_legacy_enabled" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.import_stable_collections = b;
                } else {
                    applied = false;
                }
            }
            "osu_database_enabled" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.use_osu_db = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_fps" | "fps_counter" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_fps = b;
                } else {
                    applied = false;
                }
            }
            "osu_letterboxing" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.letterboxing = b;
                } else {
                    applied = false;
                }
            }
            "osu_letterboxing_offset_x" => {
                if let Some(v) = parse_cfg_f32(val, -1.0, 1.0) {
                    t.extra.letterboxing_offset_x = v;
                } else {
                    applied = false;
                }
            }
            "osu_letterboxing_offset_y" => {
                if let Some(v) = parse_cfg_f32(val, -1.0, 1.0) {
                    t.extra.letterboxing_offset_y = v;
                } else {
                    applied = false;
                }
            }
            "osu_snaking_sliders" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.snaking_sliders = b;
                } else {
                    applied = false;
                }
            }
            "osu_slider_shrink" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.slider_shrink = b;
                } else {
                    applied = false;
                }
            }
            "osu_ui_scale" => {
                if let Some(v) = parse_cfg_f32(val, 0.5, 2.0) {
                    t.extra.ui_scale = v;
                } else {
                    applied = false;
                }
            }
            "osu_beatmap_preview_mods_live" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.beatmap_preview_mods_live = b;
                } else {
                    applied = false;
                }
            }
            "osu_ignore_beatmap_sample_volume" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.ignore_beatmap_sample_volume = b;
                } else {
                    applied = false;
                }
            }
            "mouse_sensitivity" => {
                if let Some(v) = parse_cfg_f32(val, 0.1, 6.0) {
                    t.extra.mouse_sensitivity = v;
                } else {
                    applied = false;
                }
            }
            "osu_disable_mousebuttons" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.disable_mousebuttons = b;
                } else {
                    applied = false;
                }
            }
            "osu_disable_mousewheel" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.disable_mousewheel = b;
                } else {
                    applied = false;
                }
            }
            "osu_confine_cursor_fullscreen" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.confine_cursor_fullscreen = b;
                } else {
                    applied = false;
                }
            }
            "osu_confine_cursor_windowed" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.confine_cursor_windowed = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_cursor_ripples" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_cursor_ripples = b;
                } else {
                    applied = false;
                }
            }
            "osu_automatic_cursor_size" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.automatic_cursor_size = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_cursor_trail" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_cursor_trail = b;
                } else {
                    applied = false;
                }
            }
            "osu_hide_cursor_during_gameplay" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.hide_cursor_during_gameplay = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_numbers" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_numbers = b;
                } else {
                    applied = false;
                }
            }
            "osu_number_scale_multiplier" => {
                if let Some(v) = parse_cfg_f32(val, 0.25, 2.5) {
                    t.extra.number_scale = v;
                } else {
                    applied = false;
                }
            }
            "osu_draw_approach_circles" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_approach_circles = b;
                } else {
                    applied = false;
                }
            }
            "osu_hitresult_scale" => {
                if let Some(v) = parse_cfg_f32(val, 0.25, 2.5) {
                    t.extra.hitresult_scale = v;
                } else {
                    applied = false;
                }
            }
            "osu_hitresult_draw_300s" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.hitresult_draw_300s = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_followpoints" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_followpoints = b;
                } else {
                    applied = false;
                }
            }
            "osu_slider_border_size_multiplier" => {
                if let Some(v) = parse_cfg_f32(val, 0.2, 3.0) {
                    t.extra.slider_border_size = v;
                } else {
                    applied = false;
                }
            }
            "osu_slider_alpha_multiplier" => {
                if let Some(v) = parse_cfg_f32(val, 0.1, 1.0) {
                    t.extra.slider_alpha = v;
                } else {
                    applied = false;
                }
            }
            "osu_slider_body_alpha_multiplier" => {
                if let Some(v) = parse_cfg_f32(val, 0.0, 1.0) {
                    t.extra.slider_body_alpha = v;
                } else {
                    applied = false;
                }
            }
            "osu_slider_draw_endcircle" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.slider_draw_endcircle = b;
                } else {
                    applied = false;
                }
            }
            "osu_slider_ball_tint_combo_color" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.slider_ball_tint_combo = b;
                } else {
                    applied = false;
                }
            }
            "osu_slider_border_tint_combo_color" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.slider_border_tint_combo = b;
                } else {
                    applied = false;
                }
            }
            "osu_ignore_beatmap_combo_colors" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.ignore_beatmap_combo_colors = b;
                } else {
                    applied = false;
                }
            }
            "osu_circle_rainbow" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.circle_rainbow = b;
                } else {
                    applied = false;
                }
            }
            "osu_slider_rainbow" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.slider_rainbow = b;
                } else {
                    applied = false;
                }
            }
            "osu_background_fade_during_breaks" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.background_fade_during_breaks = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_beatmap_background_image" | "osu_draw_beatmap_background" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_beatmap_background = b;
                } else {
                    applied = false;
                }
            }
            "osu_show_approach_circle_on_first_hidden_object" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.show_approach_circle_on_first_hidden = b;
                } else {
                    applied = false;
                }
            }
            "osu_skip_intro_enabled" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.skip_intro_enabled = b;
                } else {
                    applied = false;
                }
            }
            "osu_skip_breaks_enabled" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.skip_breaks_enabled = b;
                } else {
                    applied = false;
                }
            }
            "osu_notelock_type" => {
                if let Ok(v) = val.parse::<u8>() {
                    t.extra.notelock_type = v.min(2);
                } else {
                    applied = false;
                }
            }
            "osu_drain_type" => {
                if let Ok(v) = val.parse::<u8>() {
                    t.extra.drain_type = v.min(3);
                } else {
                    applied = false;
                }
            }
            "osu_drain_kill" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.drain_kill = b;
                } else {
                    applied = false;
                }
            }
            "osu_mod_suddendeath_restart" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.mod_suddendeath_restart = b;
                } else {
                    applied = false;
                }
            }
            "osu_mod_hd_slider_fast_fade" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.mod_hd_slider_fast_fade = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_hud" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_hud = b;
                } else {
                    applied = false;
                }
            }
            "osu_hud_shift_tab_toggles_everything" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.hud_shift_tab_toggles_everything = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_score" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_score = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_combo" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_combo = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_accuracy" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_accuracy = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_progressbar" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_progressbar = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_hiterrorbar" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_hiterrorbar = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_hiterrorbar_ur" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_hiterrorbar_ur = b;
                } else {
                    applied = false;
                }
            }
            "osu_hiterrorbar_show_miss_window" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.hiterrorbar_show_miss_window = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_scorebar" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_scorebar = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_scorebar_bg" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_scorebar_bg = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_inputoverlay" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_inputoverlay = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_playfield_border" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_playfield_border = b;
                } else {
                    applied = false;
                }
            }
            "osu_hud_playfield_border_size" => {
                if let Some(v) = parse_cfg_f32(val, 1.0, 20.0) {
                    t.extra.playfield_border_size = v;
                } else {
                    applied = false;
                }
            }
            "osu_hud_scale" => {
                if let Some(v) = parse_cfg_f32(val, 0.25, 2.5) {
                    t.extra.hud_scale = v;
                } else {
                    applied = false;
                }
            }
            "osu_hud_score_scale" => {
                if let Some(v) = parse_cfg_f32(val, 0.25, 2.5) {
                    t.extra.hud_score_scale = v;
                } else {
                    applied = false;
                }
            }
            "osu_hud_combo_scale" => {
                if let Some(v) = parse_cfg_f32(val, 0.25, 2.5) {
                    t.extra.hud_combo_scale = v;
                } else {
                    applied = false;
                }
            }
            "osu_hud_accuracy_scale" => {
                if let Some(v) = parse_cfg_f32(val, 0.25, 2.5) {
                    t.extra.hud_accuracy_scale = v;
                } else {
                    applied = false;
                }
            }
            "osu_hud_hiterrorbar_scale" => {
                if let Some(v) = parse_cfg_f32(val, 0.25, 2.5) {
                    t.extra.hud_hiterrorbar_scale = v;
                } else {
                    applied = false;
                }
            }
            "osu_hud_progressbar_scale" => {
                if let Some(v) = parse_cfg_f32(val, 0.25, 2.5) {
                    t.extra.hud_progressbar_scale = v;
                } else {
                    applied = false;
                }
            }
            "osu_hud_scorebar_scale" => {
                if let Some(v) = parse_cfg_f32(val, 0.25, 2.5) {
                    t.extra.hud_scorebar_scale = v;
                } else {
                    applied = false;
                }
            }
            "osu_hud_inputoverlay_scale" => {
                if let Some(v) = parse_cfg_f32(val, 0.25, 2.5) {
                    t.extra.hud_inputoverlay_scale = v;
                } else {
                    applied = false;
                }
            }
            "osu_draw_statistics_misses" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_stats_misses = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_statistics_sliderbreaks" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_stats_sliderbreaks = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_statistics_bpm" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_stats_bpm = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_statistics_ar" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_stats_ar = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_statistics_cs" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_stats_cs = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_statistics_od" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_stats_od = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_statistics_hp" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_stats_hp = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_statistics_ur" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_stats_ur = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_statistics_pp" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_stats_pp = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_statistics_perfectpp" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_stats_perfectpp = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_statistics_totalstars" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_stats_totalstars = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_scrubbing_timeline" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_scrubbing_timeline = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_scrubbing_timeline_strain_graph" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_scrubbing_timeline_strain_graph = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_songbrowser_background_image" | "osu_draw_songbrowser_background" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_songbrowser_background = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_menu_background" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_menu_background = b;
                } else {
                    applied = false;
                }
            }
            "osu_draw_rankingscreen_background_image" | "osu_draw_ranking_background" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.draw_ranking_background = b;
                } else {
                    applied = false;
                }
            }
            "osu_songbrowser_button_anim_x_push" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.songbrowser_button_anim_x_push = b;
                } else {
                    applied = false;
                }
            }
            "osu_songbrowser_button_anim_y_curve" => {
                if let Some(b) = parse_cfg_bool(val) {
                    t.extra.songbrowser_button_anim_y_curve = b;
                } else {
                    applied = false;
                }
            }
            _ => {
                applied = false;
            }
        }
        if applied {
            count += 1;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsu_gfx::Inst;

    /// A batch that draws into memory, for running a frame without a GPU.
    fn with_batch(run: impl FnOnce(&mut Batch)) {
        let mut store = vec![std::mem::MaybeUninit::<Inst>::uninit(); 16384];
        // SAFETY: the store outlives the batch and has room for its capacity.
        let mut batch = unsafe { Batch::over(store.as_mut_ptr().cast(), store.len()) };
        run(&mut batch);
    }

    fn test_tunables() -> Tunables {
        Tunables {
            master: 1.0,
            music: 0.4,
            effects: 1.0,
            offset_ms: 0.0,
            dim: 0.75,
            cursor_scale: 1.5,
            songselect_top: true,
            songselect_bottom: true,
            replay_smooth_trail: false,
            fps_cap: 1000,
            screen_mode: Default::default(),
            performance: Default::default(),
            beatmap_hitsounds: false,
            show_overlay: false,
            binds: crate::binds::defaults(),
            extra: crate::config::McOsuSettings::default(),
        }
    }

    #[test]
    fn songs_path_can_be_edited_and_applied() {
        let m = Metrics::new(1920.0, 1080.0);
        let mut o = Options::new(vec![("rsu".into(), None)], 0, "/old".into(), "FIFO");
        let mut t = test_tunables();
        let idle = Input { x: 0.0, y: 0.0, pressed: false, down: false, scroll: 0.0, keys: &[], text: "", dt: 1.0, now_ns: 0 };
        with_batch(|batch| {
            o.frame(batch, &idle, &m, &mut t);
            // Click the songs folder field (below pinned header + General heading + label).
            let mut clicked = false;
            for y in (180..400).step_by(5) {
                o.frame(batch, &Input { x: 100.0, y: y as f32, pressed: true, down: true, ..idle }, &m, &mut t);
                if o.editing_songs {
                    clicked = true;
                    break;
                }
            }
            assert!(clicked, "songs field was not clickable");
            o.frame(batch, &Input { keys: &[ui::KEY_BACKSPACE], text: "/new", ..idle }, &m, &mut t);
            assert_eq!(o.songs, "/ol/new");
            assert_eq!(o.frame(batch, &Input { keys: &[ui::KEY_ENTER], ..idle }, &m, &mut t), OptionsAction::ApplySongs);
        });
    }

    #[test]
    fn performance_profile_click() {
        let m = Metrics::new(1920.0,1080.0);
        let idle = Input { x: 0.0, y: 0.0, pressed: false, down: false, scroll: 0.0, keys: &[], text: "", dt: 1.0, now_ns: 0 };
        let mut o = Options::new(vec![("rsu".into(), None)], 0, String::new(), "FIFO");
        o.category = Category::Graphics;
        let mut t = test_tunables();
        with_batch(|batch| {
            o.frame(batch,&idle,&m,&mut t);
            for y in (185..990).step_by(5) {
                let click=Input{x:100.0,y:y as f32,pressed:true,down:true,..idle};
                o.frame(batch,&click,&m,&mut t);
                if t.performance.profile==1 {
                    for expected in [2,3] { o.frame(batch,&click,&m,&mut t); assert_eq!(t.performance.profile,expected); }
                    o.frame(batch,&Input{y:click.y+m.px(46.0)*1.3,..click},&m,&mut t);
                    assert_eq!(t.performance.mask(),1);
                    o.frame(batch,&click,&m,&mut t);
                    assert_eq!(t.performance.mask(),0);
                    assert_eq!(t.performance.flags,1);
                    t.performance.profile = 0;
                    o.search = "screen mode".into();
                    for mode in ["Exclusive", "Windowed", "Borderless"] {
                        o.frame(batch, &idle, &m, &mut t);
                        o.frame(batch, &Input { y: click.y + m.px(46.0) * 0.3, ..click }, &m, &mut t);
                        assert_eq!(t.screen_mode.label(), mode);
                    }
                    t.performance.profile = 3;
                    o.search = "early gpu wait".into();
                    o.frame(batch, &idle, &m, &mut t);
                    let toggle = Input { y: click.y + m.px(46.0) * 0.3, ..click };
                    o.frame(batch, &toggle, &m, &mut t);
                    assert_eq!(t.performance.mask(), 129);
                    o.frame(batch, &idle, &m, &mut t);
                    o.frame(batch, &toggle, &m, &mut t);
                    assert_eq!(t.performance.mask(), 1);
                    o.search = "nvidia reflex".into();
                    for mode in ["on", "boost", "off"] {
                        o.frame(batch, &idle, &m, &mut t);
                        o.frame(batch, &toggle, &m, &mut t);
                        let expected = crate::config::Config::parse(&format!(
                            "performance_profile = custom\nperformance_flags = 1\nperformance_reflex = {mode}"
                        ));
                        assert_eq!(t.performance, expected.performance);
                        assert_eq!(t.performance == crate::config::Config::parse(
                            "performance_profile = custom\nperformance_flags = 1").performance, mode == "off");
                    }
                    return;
                }
            }
            panic!("performance selector missing");
        });
    }

    #[test]
    fn replay_smooth_trail_checkbox_toggles() {
        let m = Metrics::new(1920.0, 1080.0);
        let idle = Input { x: 0.0, y: 0.0, pressed: false, down: false, scroll: 0.0, keys: &[], text: "", dt: 1.0, now_ns: 0 };
        let mut found = false;
        for y in (185..990).step_by(5) {
            let mut o = Options::new(vec![("rsu".into(), None)], 0, String::new(), "FIFO");
            o.category = Category::Gameplay;
            let mut t = test_tunables();
            with_batch(|batch| {
                o.frame(batch, &idle, &m, &mut t);
                let click = Input { x: 100.0, y: y as f32, pressed: true, down: true, ..idle };
                o.frame(batch, &click, &m, &mut t);
                if t.replay_smooth_trail {
                    found = true;
                    o.frame(batch, &click, &m, &mut t);
                    assert!(!t.replay_smooth_trail);
                }
            });
            if found {
                break;
            }
        }
        assert!(found, "checkbox was not clickable");
    }

    #[test]
    fn the_panel_changes_settings_and_closes() {
        let m = Metrics::new(1920.0, 1080.0);
        let skins = vec![("rsu".to_string(), None), ("Some Skin".to_string(), Some(PathBuf::from("/skins/some")))];
        let mut o = Options::new(skins, 0, "/songs".into(), "FIFO");
        let mut t = test_tunables();
        let idle = Input { x: 0.0, y: 0.0, pressed: false, down: false, scroll: 0.0, keys: &[], text: "", dt: 0.1, now_ns: 0 };
        with_batch(|batch| {
            for _ in 0..100 {
                assert_eq!(o.frame(batch, &idle, &m, &mut t), OptionsAction::None);
            }
            let before = t;
            // A click outside the panel closes it and changes nothing.
            let outside = Input { x: 1800.0, y: 500.0, pressed: true, down: true, ..idle };
            assert_eq!(o.frame(batch, &outside, &m, &mut t), OptionsAction::Close);
            assert_eq!(t, before);
            assert_eq!(o.frame(batch, &Input { keys: &[ui::KEY_ESC], ..idle }, &m, &mut t), OptionsAction::Close);
            assert!(o.content > 500.0 && o.panel(&m).x == 0.0);
        });
    }

    #[test]
    fn parse_mcosu_cfg_maps_cvars_and_ignores_comments() {
        let cfg = r#"
// McOsu user config
name "featherine"
osu_background_dim 0.85
osu_cursor_scale 1.25
osu_disable_mousebuttons 1
osu_draw_playfield_border 1
osu_hud_playfield_border_size 8
osu_draw_hiterrorbar_ur 1
osu_draw_inputoverlay 1
osu_hitresult_draw_300s 0
osu_notelock_type 1
osu_drain_type 3
osu_drain_kill 0
osu_letterboxing 1
osu_letterboxing_offset_x -0.25
osu_letterboxing_offset_y 0.5
osu_volume_master 0.7
osu_volume_master_inactive 0.25
osu_pause_on_focus_loss 0
osu_slider_draw_endcircle 0
osu_background_fade_during_breaks 0
osu_ignore_beatmap_sample_volume 1
osu_snaking_sliders 0
osu_slider_shrink 1
osu_draw_fps 0
osu_hud_scale 1.3
osu_hud_combo_scale 0.8
osu_draw_statistics_ur 1
osu_draw_statistics_pp 1
osu_draw_statistics_perfectpp 1
osu_draw_statistics_totalstars 1
osu_draw_scrubbing_timeline 0
osu_draw_scrubbing_timeline_strain_graph 0
unknown_cvar 42
"#;
        let mut t = test_tunables();
        let mut name = String::new();
        let n = parse_mcosu_cfg(cfg, &mut t, &mut name);
        assert_eq!(n, 32);
        assert_eq!(name, "featherine");
        assert!((t.dim - 0.85).abs() < 1e-5);
        assert!((t.cursor_scale - 1.25).abs() < 1e-5);
        assert!(t.extra.disable_mousebuttons);
        assert!(t.extra.draw_playfield_border);
        assert!((t.extra.playfield_border_size - 8.0).abs() < 1e-5);
        assert!(t.extra.draw_hiterrorbar_ur);
        assert!(t.extra.draw_inputoverlay);
        assert!(!t.extra.hitresult_draw_300s);
        assert_eq!(t.extra.notelock_type, 1);
        assert_eq!(t.extra.drain_type, 3);
        assert!(!t.extra.drain_kill);
        assert!(t.extra.letterboxing);
        assert!((t.extra.letterboxing_offset_x + 0.25).abs() < 1e-5);
        assert!((t.extra.letterboxing_offset_y - 0.5).abs() < 1e-5);
        assert!((t.master - 0.7).abs() < 1e-5);
        assert!((t.extra.master_inactive - 0.25).abs() < 1e-5);
        assert!(!t.extra.pause_on_focus_loss);
        assert!(!t.extra.slider_draw_endcircle);
        assert!(!t.extra.background_fade_during_breaks);
        assert!(t.extra.ignore_beatmap_sample_volume);
        assert!(!t.extra.snaking_sliders);
        assert!(t.extra.slider_shrink);
        assert!(!t.extra.draw_fps);
        assert!((t.extra.hud_scale - 1.3).abs() < 1e-5);
        assert!((t.extra.hud_combo_scale - 0.8).abs() < 1e-5);
        assert!(t.extra.draw_stats_ur);
        assert!(t.extra.draw_stats_pp);
        assert!(t.extra.draw_stats_perfectpp);
        assert!(t.extra.draw_stats_totalstars);
        assert!(!t.extra.draw_scrubbing_timeline);
        assert!(!t.extra.draw_scrubbing_timeline_strain_graph);
    }

    #[test]
    fn category_and_search_filtering_reduces_content_and_esc_clears_search() {
        assert!(matches_filter(Category::Hud, Category::All, "", "Draw HUD"));
        assert!(matches_filter(Category::Hud, Category::Hud, "border", "Playfield border size"));
        assert!(!matches_filter(Category::Audio, Category::Hud, "", "Master"));
        assert!(!matches_filter(Category::Hud, Category::All, "rainbow", "Draw HUD"));

        let m = Metrics::new(1920.0, 1080.0);
        let idle = Input { x: 0.0, y: 0.0, pressed: false, down: false, scroll: 0.0, keys: &[], text: "", dt: 1.0, now_ns: 0 };
        let mut o = Options::new(vec![("rsu".into(), None)], 0, "/songs".into(), "FIFO");
        let mut t = test_tunables();
        with_batch(|batch| {
            o.frame(batch, &idle, &m, &mut t);
            let full_content = o.content;

            // Filtering to a single category shrinks content substantially.
            o.category = Category::Input;
            o.frame(batch, &idle, &m, &mut t);
            let input_content = o.content;
            assert!(input_content < full_content * 0.25, "input_content={input_content}, full={full_content}");

            // Search box click + typing filters across All; Esc clears search without closing.
            o.category = Category::All;
            let click_search = Input { x: 100.0, y: 75.0, pressed: true, down: true, ..idle };
            assert_eq!(o.frame(batch, &click_search, &m, &mut t), OptionsAction::None);
            assert!(o.editing_search);
            o.frame(batch, &Input { text: "rainbow", ..idle }, &m, &mut t);
            assert_eq!(o.search, "rainbow");
            assert!(o.content < full_content * 0.15);

            assert_eq!(o.frame(batch, &Input { keys: &[ui::KEY_ESC], ..idle }, &m, &mut t), OptionsAction::None);
            assert!(o.search.is_empty());
            assert!(!o.editing_search);
        });
    }

    #[test]
    fn edit_layout_and_reset_classic_buttons_work() {
        let m = Metrics::new(1920.0, 1080.0);
        let idle = Input { x: 0.0, y: 0.0, pressed: false, down: false, scroll: 0.0, keys: &[], text: "", dt: 1.0, now_ns: 0 };

        // 1. Click "Edit Song Select Layout" via search filter.
        let mut o = Options::new(vec![("rsu".into(), None)], 0, "/songs".into(), "FIFO");
        o.search = "Edit Song Select Layout".into();
        let mut t = test_tunables();
        let mut triggered = false;
        with_batch(|batch| {
            o.frame(batch, &idle, &m, &mut t);
            for y in (190..450).step_by(6) {
                let click = Input { x: 200.0, y: y as f32, pressed: true, down: true, ..idle };
                if o.frame(batch, &click, &m, &mut t) == OptionsAction::Close && o.take_edit_layout() {
                    triggered = true;
                    assert!(!o.take_edit_layout());
                    break;
                }
            }
        });
        assert!(triggered, "Edit Song Select Layout button was not clickable");

        // 2. Click "Reset Song Select to Classic" via search filter.
        let mut o2 = Options::new(vec![("rsu".into(), None)], 0, "/songs".into(), "FIFO");
        o2.search = "Reset Song Select to Classic".into();
        let mut t2 = test_tunables();
        t2.extra.layout.row_height_scale = 1.6;
        t2.extra.layout.show_scores = false;
        t2.extra.layout.show_bottom_buttons = false;
        t2.songselect_top = true;
        t2.songselect_bottom = true;
        let mut reset_clicked = false;
        with_batch(|batch| {
            o2.frame(batch, &idle, &m, &mut t2);
            for y in (190..450).step_by(6) {
                let click = Input { x: 200.0, y: y as f32, pressed: true, down: true, ..idle };
                o2.frame(batch, &click, &m, &mut t2);
                if t2.extra.layout == crate::config::SongSelectLayout::default()
                    && !t2.songselect_top
                    && !t2.songselect_bottom
                {
                    reset_clicked = true;
                    break;
                }
            }
        });
        assert!(reset_clicked, "Reset Song Select to Classic button did not reset layout");
    }
}
