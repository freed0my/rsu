//! Live Song Select layout editor: draws block guide overlays over the live
//! Song Select screen and provides a compact floating control panel for
//! tweaking `SongSelectLayout` and skin top/bottom panels with instant preview,
//! Apply, Cancel (full rollback), and Reset Classic.

use crate::config::SongSelectLayout;
use crate::text::StackStr;
use crate::ui::{self, Input, Metrics, Rect, Scroll};
use rsu_gfx::Batch;
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutEditorAction {
    None,
    Apply,
    Cancel,
}

const SLIDER_COUNT: usize = 7;

const OVERLAY_PALETTE: [[u8; 3]; 6] = [
    [0, 195, 255],   // Map list — cyan
    [115, 220, 115], // Scoreboard — green
    [255, 195, 65],  // Metadata — amber
    [195, 130, 255], // Search — violet
    [255, 125, 175], // Filters — pink
    [90, 225, 200],  // Bottom bar — teal
];

pub struct LayoutEditor {
    snapshot_layout: SongSelectLayout,
    snapshot_top: bool,
    snapshot_bottom: bool,
    grabbed_slider: Option<usize>,
    scroll: Scroll,
    content: f32,
    panel_offset: (f32, f32),
    panel_drag: Option<(f32, f32, f32, f32)>,
}

impl LayoutEditor {
    pub fn new(layout: SongSelectLayout, top: bool, bottom: bool) -> Self {
        Self {
            snapshot_layout: layout,
            snapshot_top: top,
            snapshot_bottom: bottom,
            grabbed_slider: None,
            scroll: Scroll::default(),
            content: 0.0,
            panel_offset: (0.0, 0.0),
            panel_drag: None,
        }
    }

    fn restore_snapshot(&self, layout: &mut SongSelectLayout, top: &mut bool, bottom: &mut bool) {
        *layout = self.snapshot_layout;
        *top = self.snapshot_top;
        *bottom = self.snapshot_bottom;
    }

    /// Current screen-space rectangle of the floating editor panel.
    pub fn panel_rect(&self, m: &Metrics) -> Rect {
        let margin = m.px(16.0);
        let w = m.px(460.0).min(m.w * 0.44).max(m.px(320.0)).min((m.w - 2.0 * margin).max(200.0));
        let h = (m.h * 0.78).min(m.px(740.0)).max(m.px(420.0)).min((m.h - 2.0 * margin).max(240.0));
        let base_x = margin;
        let base_y = (m.h - h - margin).max(margin);
        let max_x = (m.w - w - m.px(8.0)).max(m.px(8.0));
        let max_y = (m.h - h - m.px(8.0)).max(m.px(8.0));
        let x = (base_x + self.panel_offset.0).clamp(m.px(8.0), max_x);
        let y = (base_y + self.panel_offset.1).clamp(m.px(8.0), max_y);
        Rect::new(x, y, w, h)
    }

    /// Draw block outlines + floating editor panel and process one frame of input.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        batch: &mut Batch,
        input: &Input,
        m: &Metrics,
        rects: &[(&str, Rect, bool)],
        layout: &mut SongSelectLayout,
        top: &mut bool,
        bottom: &mut bool,
    ) -> LayoutEditorAction {
        // 1. Draw live block guide overlays behind the floating panel.
        draw_block_overlays(batch, m, rects);

        // Esc cancels immediately and restores the snapshot.
        if input.key(ui::KEY_ESC) {
            self.restore_snapshot(layout, top, bottom);
            return LayoutEditorAction::Cancel;
        }

        // 2. Floating editor panel geometry & title-bar dragging.
        let header_h = m.px(48.0);
        let footer_h = m.px(56.0);
        let pre_panel = self.panel_rect(m);
        let pre_header = Rect::new(pre_panel.x, pre_panel.y, pre_panel.w, header_h);

        if input.pressed && input.over(pre_header) && self.grabbed_slider.is_none() {
            self.panel_drag = Some((input.x, input.y, self.panel_offset.0, self.panel_offset.1));
        }
        if let Some((sx, sy, ox, oy)) = self.panel_drag {
            if input.down {
                self.panel_offset = (ox + (input.x - sx), oy + (input.y - sy));
            } else {
                self.panel_drag = None;
            }
        }
        if !input.down {
            self.grabbed_slider = None;
        }

        let panel = self.panel_rect(m);
        let pad = m.px(16.0);
        let inner_x = panel.x + pad;
        let inner_w = (panel.w - 2.0 * pad).max(120.0);
        let body_top = panel.y + header_h;
        let body_bottom = panel.y + panel.h - footer_h;
        let body = Rect::new(panel.x, body_top, panel.w, (body_bottom - body_top).max(0.0));

        // Panel backdrop + border.
        let radius = m.px(8.0);
        batch.rrect(panel.x, panel.y, panel.w, panel.h, radius, [14, 16, 22, 238]);
        batch.frame(panel.x, panel.y, panel.w, panel.h, radius, m.px(1.5).max(1.0), [0, 190, 255, 160]);

        // Scroll update inside body (disabled while dragging a slider or the panel).
        let drag_area = if self.grabbed_slider.is_some() || self.panel_drag.is_some() {
            Rect::default()
        } else {
            body
        };
        let px = m.px(ui::FONT_DEFAULT) * 0.88;
        let slider_h = m.px(42.0);
        let check_h = m.px(32.0);
        self.scroll.update(input, drag_area, self.content, body.h, slider_h * 1.4, m.px(10.0));

        let in_body = input.over(body) && self.panel_drag.is_none();
        let visible = |y_pos: f32, h: f32| y_pos + h > body_top && y_pos < body_bottom;
        let live = |r: Rect| r.y + r.h > body_top && r.y < body_bottom;
        let click_live = |r: Rect| in_body && input.clicked(r) && live(r);

        let content_top = body_top + m.px(8.0) - self.scroll.pos;
        let mut y = content_top;
        let mut val_buf = StackStr::<32>::new();

        // Section: Dimensions & Scale
        draw_section_heading(batch, m, inner_x, inner_w, &mut y, px, body_top, body_bottom, "Dimensions & Scale");

        let sliders: [(&str, f32, f32, &mut f32); SLIDER_COUNT] = [
            ("Row height", 0.6, 1.8, &mut layout.row_height_scale),
            ("List width", 0.6, 1.5, &mut layout.list_width_scale),
            ("Row gap", 0.0, 2.0, &mut layout.row_gap_scale),
            ("Selection offset", 0.0, 2.0, &mut layout.selected_offset_scale),
            ("Scoreboard width", 0.6, 1.6, &mut layout.scores_width_scale),
            ("Scoreboard height", 0.5, 1.5, &mut layout.scores_height_scale),
            ("Score density", 0.7, 1.5, &mut layout.scores_density),
        ];

        for (idx, (label, min_v, max_v, field)) in sliders.into_iter().enumerate() {
            let label_w = inner_w * 0.44;
            let value_w = inner_w * 0.16;
            let track_r = Rect::new(
                inner_x + label_w,
                y + slider_h * 0.16,
                (inner_w - label_w - value_w).max(40.0),
                slider_h * 0.68,
            );
            if in_body && input.pressed && input.over(track_r) && live(track_r) {
                self.grabbed_slider = Some(idx);
            }
            let span = (max_v - min_v).max(1e-4);
            let norm = ((*field - min_v) / span).clamp(0.0, 1.0);
            let grabbed = self.grabbed_slider == Some(idx);

            if visible(y, slider_h) || grabbed {
                if visible(y, slider_h) {
                    let ty = y + (slider_h - ui::cap(px)) * 0.5;
                    ui::text(batch, inner_x, ty, px, ui::WHITE, ui::fit(px, label, label_w - m.px(6.0)));
                    val_buf.clear();
                    let _ = write!(val_buf, "{:.2}x", *field);
                    ui::right_aligned(batch, inner_x + inner_w, ty, px, [185, 210, 230, 255], val_buf.as_str());
                }
                if let Some(v) = ui::slider(batch, input, track_r, norm, grabbed) {
                    let raw = min_v + v * span;
                    *field = ((raw * 20.0).round() / 20.0).clamp(min_v, max_v);
                }
            }
            y += slider_h;
        }

        y += m.px(6.0);

        // Section: Visible Elements
        draw_section_heading(batch, m, inner_x, inner_w, &mut y, px, body_top, body_bottom, "Visible Elements");

        let checkboxes: [(&str, &mut bool); 9] = [
            ("Scoreboard", &mut layout.show_scores),
            ("Metadata", &mut layout.show_metadata),
            ("Search box", &mut layout.show_search),
            ("Filters / Tabs", &mut layout.show_filters),
            ("Bottom buttons", &mut layout.show_bottom_buttons),
            ("Stars", &mut layout.show_stars),
            ("Secondary meta", &mut layout.show_secondary_meta),
            ("Top skin panel", top),
            ("Bottom skin panel", bottom),
        ];

        let two_cols = inner_w >= m.px(320.0);
        if two_cols {
            let col_gap = m.px(10.0);
            let col_w = (inner_w - col_gap) * 0.5;
            for (i, (label, flag)) in checkboxes.into_iter().enumerate() {
                let col = i % 2;
                let row_y = y + (i / 2) as f32 * check_h;
                let r = Rect::new(inner_x + col as f32 * (col_w + col_gap), row_y, col_w, check_h);
                if visible(row_y, check_h) {
                    ui::checkbox(batch, input, r, *flag, ui::fit(px, label, col_w - check_h * 1.15), px);
                }
                if click_live(r) {
                    *flag = !*flag;
                }
            }
            let rows = (9 + 1) / 2;
            y += rows as f32 * check_h;
        } else {
            for (label, flag) in checkboxes {
                let r = Rect::new(inner_x, y, inner_w, check_h);
                if visible(y, check_h) {
                    ui::checkbox(batch, input, r, *flag, ui::fit(px, label, inner_w - check_h * 1.15), px);
                }
                if click_live(r) {
                    *flag = !*flag;
                }
                y += check_h;
            }
        }

        self.content = (y - content_top) + m.px(12.0);

        // 3. Pinned Header (drawn over scrolled content so it clips cleanly).
        batch.rrect(panel.x, panel.y, panel.w, header_h, radius, [20, 24, 34, 255]);
        batch.rect(panel.x, body_top - m.px(1.5), panel.w, m.px(1.5), [255, 255, 255, 45]);
        let title_px = m.px(ui::FONT_DEFAULT) * 1.05;
        ui::text(
            batch,
            inner_x,
            panel.y + m.px(9.0),
            title_px,
            ui::WHITE,
            "Song Select Layout Editor",
        );
        let hint_px = px * 0.78;
        ui::text(
            batch,
            inner_x,
            panel.y + header_h - ui::cap(hint_px) - m.px(6.0),
            hint_px,
            [150, 165, 185, 220],
            "Drag header to move  ·  Esc to cancel",
        );

        // 4. Pinned Footer with Apply, Reset Classic, and Cancel buttons.
        batch.rrect(panel.x, body_bottom, panel.w, footer_h, radius, [18, 20, 28, 255]);
        batch.rect(panel.x, body_bottom, panel.w, m.px(1.5), [255, 255, 255, 45]);

        let btn_gap = m.px(8.0);
        let btn_h = footer_h - m.px(16.0);
        let btn_y = body_bottom + m.px(8.0);
        let btn_w = (inner_w - 2.0 * btn_gap) / 3.0;
        let apply_r = Rect::new(inner_x, btn_y, btn_w, btn_h);
        let reset_r = Rect::new(inner_x + btn_w + btn_gap, btn_y, btn_w, btn_h);
        let cancel_r = Rect::new(inner_x + 2.0 * (btn_w + btn_gap), btn_y, btn_w, btn_h);

        let btn_px = px * 0.95;
        ui::button(batch, apply_r, [36, 140, 92], "Apply", btn_px, input.over(apply_r));
        ui::button(batch, reset_r, [115, 84, 40], "Reset Classic", btn_px, input.over(reset_r));
        ui::button(batch, cancel_r, [165, 52, 82], "Cancel", btn_px, input.over(cancel_r));

        if self.panel_drag.is_none() {
            if input.clicked(apply_r) {
                return LayoutEditorAction::Apply;
            }
            if input.clicked(reset_r) {
                *layout = SongSelectLayout::default();
                *top = false;
                *bottom = false;
                return LayoutEditorAction::None;
            }
            if input.clicked(cancel_r) {
                self.restore_snapshot(layout, top, bottom);
                return LayoutEditorAction::Cancel;
            }
        }

        LayoutEditorAction::None
    }
}

fn draw_section_heading(
    batch: &mut Batch,
    m: &Metrics,
    x: f32,
    w: f32,
    y: &mut f32,
    px: f32,
    body_top: f32,
    body_bottom: f32,
    title: &str,
) {
    let head_px = px * 0.96;
    let h = ui::cap(head_px) + m.px(10.0);
    if *y + h > body_top && *y < body_bottom {
        ui::text(batch, x, *y, head_px, [0, 195, 255, 240], title);
        batch.rect(x, *y + ui::cap(head_px) + m.px(4.0), w, m.px(1.5), [0, 195, 255, 95]);
    }
    *y += h;
}

fn draw_block_overlays(batch: &mut Batch, m: &Metrics, rects: &[(&str, Rect, bool)]) {
    let pill_px = m.px(ui::FONT_DEFAULT) * 0.72;
    let pad_x = m.px(7.0);
    let pad_y = m.px(3.0);
    let pill_h = ui::cap(pill_px) + 2.0 * pad_y;
    let border_w = m.px(2.0).max(1.5);
    let dash = m.px(10.0);
    let gap = m.px(7.0);
    let mut label_buf = StackStr::<64>::new();

    for (i, &(label, r, vis)) in rects.iter().enumerate() {
        if r.w <= 0.5 || r.h <= 0.5 {
            continue;
        }
        let col = OVERLAY_PALETTE[i % OVERLAY_PALETTE.len()];
        if vis {
            batch.rrect(r.x, r.y, r.w, r.h, m.px(4.0), [col[0], col[1], col[2], 18]);
            batch.frame(r.x, r.y, r.w, r.h, m.px(4.0), border_w, [col[0], col[1], col[2], 210]);
        } else {
            draw_dashed_rect(batch, r, border_w, dash, gap, [col[0], col[1], col[2], 100]);
        }

        label_buf.clear();
        if vis {
            let _ = write!(label_buf, "{label}");
        } else {
            let _ = write!(label_buf, "{label} (hidden)");
        }
        let tw = ui::text_width(pill_px, label_buf.as_str());
        let pill_w = (tw + 2.0 * pad_x).min(r.w.max(m.px(60.0)));
        let px_x = (r.x + m.px(4.0)).clamp(0.0, (m.w - pill_w).max(0.0));
        let px_y = (r.y + m.px(4.0)).clamp(0.0, (m.h - pill_h).max(0.0));

        let bg_alpha = if vis { 215 } else { 150 };
        let fg_alpha = if vis { 255 } else { 170 };
        batch.rrect(px_x, px_y, pill_w, pill_h, m.px(4.0), [12, 14, 20, bg_alpha]);
        batch.frame(px_x, px_y, pill_w, pill_h, m.px(4.0), 1.0, [col[0], col[1], col[2], if vis { 220 } else { 110 }]);
        ui::text(
            batch,
            px_x + pad_x,
            px_y + pad_y,
            pill_px,
            [255, 255, 255, fg_alpha],
            ui::fit(pill_px, label_buf.as_str(), (pill_w - 2.0 * pad_x).max(0.0)),
        );
    }
}

fn draw_dashed_rect(batch: &mut Batch, r: Rect, thickness: f32, dash: f32, gap: f32, colour: [u8; 4]) {
    let step = (dash + gap).max(2.0);
    // Top and bottom edges
    let mut x = r.x;
    while x < r.x + r.w {
        let len = dash.min(r.x + r.w - x);
        batch.rect(x, r.y, len, thickness, colour);
        batch.rect(x, r.y + r.h - thickness, len, thickness, colour);
        x += step;
    }
    // Left and right edges
    let mut y = r.y;
    while y < r.y + r.h {
        let len = dash.min(r.y + r.h - y);
        batch.rect(r.x, y, thickness, len, colour);
        batch.rect(r.x + r.w - thickness, y, thickness, len, colour);
        y += step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsu_gfx::Inst;

    fn with_batch(run: impl FnOnce(&mut Batch)) {
        let mut store = vec![std::mem::MaybeUninit::<Inst>::uninit(); 16384];
        // SAFETY: store outlives batch and matches its capacity.
        let mut batch = unsafe { Batch::over(store.as_mut_ptr().cast(), store.len()) };
        run(&mut batch);
    }

    fn idle_input() -> Input<'static> {
        Input {
            x: 0.0,
            y: 0.0,
            pressed: false,
            down: false,
            scroll: 0.0,
            keys: &[],
            text: "",
            dt: 0.016,
            now_ns: 0,
        }
    }

    fn sample_rects() -> [(&'static str, Rect, bool); 6] {
        [
            ("Map list", Rect::new(1000.0, 120.0, 900.0, 820.0), true),
            ("Scoreboard", Rect::new(20.0, 220.0, 420.0, 560.0), true),
            ("Metadata", Rect::new(20.0, 10.0, 560.0, 110.0), true),
            ("Search", Rect::new(1150.0, 20.0, 420.0, 44.0), false),
            ("Filters", Rect::new(1150.0, 72.0, 740.0, 40.0), true),
            ("Bottom bar", Rect::new(0.0, 990.0, 1920.0, 90.0), true),
        ]
    }

    fn footer_button_centres(ed: &LayoutEditor, m: &Metrics) -> ((f32, f32), (f32, f32), (f32, f32)) {
        let panel = ed.panel_rect(m);
        let pad = m.px(16.0);
        let footer_h = m.px(56.0);
        let inner_x = panel.x + pad;
        let inner_w = (panel.w - 2.0 * pad).max(120.0);
        let body_bottom = panel.y + panel.h - footer_h;
        let btn_gap = m.px(8.0);
        let btn_h = footer_h - m.px(16.0);
        let btn_y = body_bottom + m.px(8.0);
        let btn_w = (inner_w - 2.0 * btn_gap) / 3.0;
        let apply = Rect::new(inner_x, btn_y, btn_w, btn_h).centre();
        let reset = Rect::new(inner_x + btn_w + btn_gap, btn_y, btn_w, btn_h).centre();
        let cancel = Rect::new(inner_x + 2.0 * (btn_w + btn_gap), btn_y, btn_w, btn_h).centre();
        (apply, reset, cancel)
    }

    #[test]
    fn cancel_button_and_esc_restore_snapshot() {
        let m = Metrics::new(1920.0, 1080.0);
        let initial = SongSelectLayout {
            row_height_scale: 1.25,
            show_scores: false,
            ..SongSelectLayout::default()
        };
        let mut layout = initial;
        let mut top = true;
        let mut bottom = false;
        let mut ed = LayoutEditor::new(layout, top, bottom);
        let rects = sample_rects();
        let idle = idle_input();

        // Mutate live state as if user edited sliders/checkboxes.
        layout.row_height_scale = 0.75;
        layout.show_scores = true;
        layout.show_metadata = false;
        top = false;
        bottom = true;

        let (_, _, (cx, cy)) = footer_button_centres(&ed, &m);
        with_batch(|batch| {
            let click_cancel = Input { x: cx, y: cy, pressed: true, down: true, ..idle };
            let act = ed.frame(batch, &click_cancel, &m, &rects, &mut layout, &mut top, &mut bottom);
            assert_eq!(act, LayoutEditorAction::Cancel);
        });
        assert_eq!(layout, initial);
        assert!(top);
        assert!(!bottom);

        // Esc also restores snapshot.
        layout.list_width_scale = 1.4;
        top = false;
        with_batch(|batch| {
            let esc = Input { keys: &[ui::KEY_ESC], ..idle };
            let act = ed.frame(batch, &esc, &m, &rects, &mut layout, &mut top, &mut bottom);
            assert_eq!(act, LayoutEditorAction::Cancel);
        });
        assert_eq!(layout, initial);
        assert!(top);
        assert!(!bottom);
    }

    #[test]
    fn reset_classic_sets_defaults_and_disables_skin_panels() {
        let m = Metrics::new(1920.0, 1080.0);
        let mut layout = SongSelectLayout {
            row_height_scale: 1.6,
            list_width_scale: 0.7,
            show_scores: false,
            show_metadata: false,
            show_search: false,
            show_filters: false,
            show_bottom_buttons: false,
            ..SongSelectLayout::default()
        };
        let mut top = true;
        let mut bottom = true;
        let mut ed = LayoutEditor::new(layout, top, bottom);
        let rects = sample_rects();
        let idle = idle_input();

        let (_, (rx, ry), _) = footer_button_centres(&ed, &m);
        with_batch(|batch| {
            let click_reset = Input { x: rx, y: ry, pressed: true, down: true, ..idle };
            let act = ed.frame(batch, &click_reset, &m, &rects, &mut layout, &mut top, &mut bottom);
            assert_eq!(act, LayoutEditorAction::None);
        });
        assert_eq!(layout, SongSelectLayout::default());
        assert!(!top);
        assert!(!bottom);
    }

    #[test]
    fn apply_keeps_edits_and_returns_apply() {
        let m = Metrics::new(1920.0, 1080.0);
        let mut layout = SongSelectLayout::default();
        let mut top = false;
        let mut bottom = false;
        let mut ed = LayoutEditor::new(layout, top, bottom);
        let rects = sample_rects();
        let idle = idle_input();

        layout.row_height_scale = 1.35;
        top = true;

        let ((ax, ay), _, _) = footer_button_centres(&ed, &m);
        with_batch(|batch| {
            let click_apply = Input { x: ax, y: ay, pressed: true, down: true, ..idle };
            let act = ed.frame(batch, &click_apply, &m, &rects, &mut layout, &mut top, &mut bottom);
            assert_eq!(act, LayoutEditorAction::Apply);
        });
        assert!((layout.row_height_scale - 1.35).abs() < 1e-5);
        assert!(top);
    }

    #[test]
    fn slider_and_checkbox_interactions_mutate_layout() {
        let m = Metrics::new(1920.0, 1080.0);
        let mut layout = SongSelectLayout::default();
        let mut top = false;
        let mut bottom = false;
        let mut ed = LayoutEditor::new(layout, top, bottom);
        let rects = sample_rects();
        let idle = idle_input();
        let panel = ed.panel_rect(&m);

        // Scan across the panel body to grab the first slider (Row height) and drag it right.
        let mut slider_changed = false;
        with_batch(|batch| {
            ed.frame(batch, &idle, &m, &rects, &mut layout, &mut top, &mut bottom);
            let drag_x = panel.x + panel.w * 0.72;
            for step in 0..40 {
                let y = panel.y + m.px(56.0) + step as f32 * m.px(4.0);
                let press = Input { x: drag_x, y, pressed: true, down: true, ..idle };
                ed.frame(batch, &press, &m, &rects, &mut layout, &mut top, &mut bottom);
                if (layout.row_height_scale - 1.0).abs() > 0.04 {
                    slider_changed = true;
                    // Release mouse
                    ed.frame(batch, &idle, &m, &rects, &mut layout, &mut top, &mut bottom);
                    break;
                }
            }
            assert!(slider_changed, "Row height slider did not respond to click/drag");

            // Scan across the lower body to click a checkbox (e.g. Scoreboard).
            let mut checkbox_toggled = false;
            let click_x = panel.x + m.px(40.0);
            for step in 0..100 {
                let y = panel.y + m.px(320.0) + step as f32 * m.px(4.0);
                let click = Input { x: click_x, y, pressed: true, down: true, ..idle };
                ed.frame(batch, &click, &m, &rects, &mut layout, &mut top, &mut bottom);
                if !layout.show_scores {
                    checkbox_toggled = true;
                    break;
                }
            }
            assert!(checkbox_toggled, "Scoreboard checkbox did not toggle on click");
        });
    }
}
