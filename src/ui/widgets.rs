//! Small custom widgets shared by the panels.

use egui::{Align2, Color32, CornerRadius, FontId, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};

use super::theme::{self, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    Off,
    Partial,
    On,
}

/// 16 px checkbox with a tri-state look. Returns a response that is `clicked()` on toggle.
pub fn checkbox(ui: &mut Ui, p: &Palette, state: Check, enabled: bool) -> Response {
    let size = 16.0;
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::splat(size),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let painter = ui.painter_at(rect.expand(1.0));
    let r = CornerRadius::same(theme::RADIUS_SM);
    let box_rect = rect.shrink(0.5);
    let filled = state != Check::Off;
    let (fill, stroke) = match (enabled, filled) {
        (false, _) => (p.bg_tertiary, Stroke::new(1.0, p.border)),
        (true, true) => (
            if resp.hovered() {
                p.primary_hover
            } else {
                p.primary
            },
            Stroke::NONE,
        ),
        (true, false) => (
            p.bg,
            Stroke::new(
                1.2,
                if resp.hovered() {
                    p.primary
                } else {
                    p.text_secondary.gamma_multiply(0.7)
                },
            ),
        ),
    };
    painter.rect(box_rect, r, fill, stroke, egui::StrokeKind::Inside);
    let c = rect.center();
    let white = Stroke::new(2.0, Color32::WHITE);
    match state {
        Check::On if enabled => {
            painter.line_segment(
                [pos2(c.x - 4.0, c.y + 0.2), pos2(c.x - 1.2, c.y + 3.0)],
                white,
            );
            painter.line_segment(
                [pos2(c.x - 1.2, c.y + 3.0), pos2(c.x + 4.2, c.y - 3.2)],
                white,
            );
        }
        Check::Partial if enabled => {
            painter.line_segment([pos2(c.x - 4.0, c.y), pos2(c.x + 4.0, c.y)], white);
        }
        _ => {}
    }
    resp.on_hover_cursor(if enabled {
        egui::CursorIcon::PointingHand
    } else {
        egui::CursorIcon::NotAllowed
    })
}

/// Square, frameless icon button with a hover background and tooltip.
pub fn icon_button(ui: &mut Ui, p: &Palette, icon: &str, tooltip: &str) -> Response {
    icon_button_sized(ui, p, icon, tooltip, 28.0, 16.0, false)
}

pub fn icon_button_sized(
    ui: &mut Ui,
    p: &Palette,
    icon: &str,
    tooltip: &str,
    side: f32,
    font: f32,
    active: bool,
) -> Response {
    let enabled = ui.is_enabled();
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
    let bg = if active {
        p.primary_soft
    } else if resp.is_pointer_button_down_on() {
        p.active
    } else if resp.hovered() && enabled {
        p.hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(theme::RADIUS_MD), bg);
    let color = if !enabled {
        p.text_disabled
    } else if active {
        p.primary
    } else if resp.hovered() {
        p.text
    } else {
        p.text_secondary
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(font),
        color,
    );
    let resp = if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    };
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Pill-shaped label (`Binary`, `Skipped`, …).
pub fn badge(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), FontId::proportional(10.5), fg);
    let size = galley.size() + vec2(10.0, 3.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(255), bg);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, fg);
    resp
}

/// iOS-style switch followed by a label. Returns true when toggled.
pub fn toggle(ui: &mut Ui, p: &Palette, on: &mut bool, label: &str, tooltip: &str) -> bool {
    let w: f32 = 30.0;
    let h: f32 = 17.0;
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::proportional(13.0), p.text);
    let total = vec2(w + 8.0 + galley.size().x, h.max(galley.size().y));
    let (rect, mut resp) = ui.allocate_exact_size(total, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let track = egui::Rect::from_min_size(pos2(rect.min.x, rect.center().y - h / 2.0), vec2(w, h));
    let off_col = if p.dark {
        p.active
    } else {
        Color32::from_gray(205)
    };
    let col = lerp_color(off_col, p.primary, t);
    ui.painter()
        .rect_filled(track, CornerRadius::same(255), col);
    let knob_x = egui::lerp(track.left() + h / 2.0..=track.right() - h / 2.0, t);
    ui.painter().circle_filled(
        pos2(knob_x, track.center().y),
        h / 2.0 - 2.5,
        Color32::WHITE,
    );
    let text_pos = pos2(track.right() + 8.0, rect.center().y - galley.size().y / 2.0);
    let text_col = if resp.hovered() {
        p.text
    } else {
        p.text_secondary
    };
    ui.painter().galley(text_pos, galley, text_col);
    let resp = if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    };
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .changed()
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        l(a.r(), b.r()),
        l(a.g(), b.g()),
        l(a.b(), b.b()),
        l(a.a(), b.a()),
    )
}

/// Primary call-to-action button (full width when `width` is given).
pub fn primary_button(
    ui: &mut Ui,
    p: &Palette,
    text: &str,
    enabled: bool,
    width: Option<f32>,
) -> Response {
    let font = theme::bold(14.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font, p.cta_text);
    let size = vec2(width.unwrap_or(galley.size().x + 32.0), 38.0);
    let (rect, resp) = ui.allocate_exact_size(
        size,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let fill = if !enabled {
        if p.dark {
            p.active
        } else {
            Color32::from_gray(200)
        }
    } else if resp.is_pointer_button_down_on() || resp.hovered() {
        p.cta_hover
    } else {
        p.cta
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(theme::RADIUS_LG), fill);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, p.cta_text);
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// Secondary outlined button with an optional leading icon.
pub fn secondary_button(ui: &mut Ui, p: &Palette, icon: Option<&str>, text: &str) -> Response {
    let label = match icon {
        Some(i) => format!("{i}  {text}"),
        None => text.to_string(),
    };
    let enabled = ui.is_enabled();
    let galley = ui
        .painter()
        .layout_no_wrap(label, FontId::proportional(13.0), p.text);
    let size = vec2(galley.size().x + 22.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let fill = if resp.hovered() && enabled {
        p.hover
    } else {
        p.bg
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(theme::RADIUS_MD),
        fill,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    let col = if enabled { p.text } else { p.text_disabled };
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, col);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Search field with a magnifier icon and a clear button.
pub fn search_field(ui: &mut Ui, p: &Palette, text: &mut String, hint: &str, id: &str) -> Response {
    let frame = egui::Frame::new()
        .fill(p.bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(theme::RADIUS_MD))
        .inner_margin(egui::Margin::symmetric(8, 3));
    frame
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(
                    egui::RichText::new(super::icons::MAGNIFYING_GLASS).color(p.text_secondary),
                );
                // Fixed slots: the text field gets exactly what is left after the clear-button
                // slot, so typing never changes the width (an overshoot makes the panel grow).
                let slot = 20.0;
                let edit_w = (ui.available_width() - slot - ui.spacing().item_spacing.x).max(20.0);
                let resp = ui.add_sized(
                    [edit_w, 20.0],
                    egui::TextEdit::singleline(text)
                        .id_salt(id)
                        .hint_text(hint)
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY),
                );
                if text.is_empty() {
                    ui.allocate_exact_size(egui::vec2(slot, slot), Sense::hover());
                } else if icon_button_sized(
                    ui,
                    p,
                    super::icons::X,
                    "Clear search",
                    slot,
                    12.0,
                    false,
                )
                .clicked()
                {
                    text.clear();
                }
                resp
            })
            .inner
        })
        .inner
}

/// Section caption (uppercase, muted).
pub fn caption(ui: &mut Ui, p: &Palette, text: &str) {
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .size(11.0)
            .color(p.text_secondary)
            .strong(),
    );
}
