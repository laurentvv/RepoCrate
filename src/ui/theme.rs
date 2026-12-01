//! Colors, fonts and egui visuals. Tokens follow PasteMax `src/styles/index.css`.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Shadow, Stroke, Theme};

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub primary: Color32,
    pub primary_hover: Color32,
    pub primary_soft: Color32,
    pub bg: Color32,
    pub bg_secondary: Color32,
    pub bg_tertiary: Color32,
    pub selected: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_disabled: Color32,
    pub border: Color32,
    pub hover: Color32,
    pub active: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub error: Color32,
    pub cta: Color32,
    pub cta_hover: Color32,
    pub cta_text: Color32,
}

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

impl Palette {
    pub const LIGHT: Palette = Palette {
        dark: false,
        primary: hex(0x0e639c),
        primary_hover: hex(0x0c5183),
        primary_soft: Color32::from_rgba_premultiplied(14, 99, 156, 28),
        bg: hex(0xffffff),
        bg_secondary: hex(0xf8f8f8),
        bg_tertiary: hex(0xf1f1f1),
        selected: hex(0xeef4fa),
        text: hex(0x111111),
        text_secondary: hex(0x666666),
        text_disabled: hex(0xb4b4b4),
        border: hex(0xe0e0e0),
        hover: hex(0xf2f2f2),
        active: hex(0xe9e9e9),
        success: hex(0x2ecc71),
        warning: hex(0xf39c12),
        error: hex(0xe74c3c),
        cta: hex(0x000000),
        cta_hover: hex(0x333333),
        cta_text: hex(0xffffff),
    };

    pub const DARK: Palette = Palette {
        dark: true,
        primary: hex(0x4d9cd6),
        primary_hover: hex(0x1177be),
        primary_soft: Color32::from_rgba_premultiplied(14, 99, 156, 60),
        bg: hex(0x1e1e1e),
        bg_secondary: hex(0x252526),
        bg_tertiary: hex(0x2d2d2d),
        selected: hex(0x2a2d2e),
        text: hex(0xe8e8e8),
        text_secondary: hex(0xbbbbbb),
        text_disabled: hex(0x808080),
        border: hex(0x333333),
        hover: hex(0x333333),
        active: hex(0x3d3d3d),
        success: hex(0x2ecc71),
        warning: hex(0xf39c12),
        error: hex(0xe74c3c),
        cta: hex(0x0e639c),
        cta_hover: hex(0x1177be),
        cta_text: hex(0xffffff),
    };

    pub fn for_theme(theme: Theme) -> Self {
        match theme {
            Theme::Dark => Self::DARK,
            Theme::Light => Self::LIGHT,
        }
    }
}

pub const RADIUS_SM: u8 = 4;
pub const RADIUS_MD: u8 = 6;
pub const RADIUS_LG: u8 = 8;

/// Install fonts and both light/dark styles.
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    for theme in [Theme::Light, Theme::Dark] {
        let p = Palette::for_theme(theme);
        ctx.style_mut_of(theme, |style| apply(style, &p));
    }
}

fn apply(style: &mut egui::Style, p: &Palette) {
    use egui::{FontId, TextStyle};
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(11.5)),
        (TextStyle::Body, FontId::proportional(13.5)),
        (TextStyle::Button, FontId::proportional(13.5)),
        (TextStyle::Heading, FontId::proportional(18.0)),
        (TextStyle::Monospace, FontId::monospace(13.0)),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.interact_size.y = 26.0;
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating = true;

    let v = &mut style.visuals;
    *v = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = p.bg;
    v.window_fill = p.bg;
    v.faint_bg_color = p.bg_secondary;
    v.extreme_bg_color = p.bg_secondary;
    v.text_edit_bg_color = Some(p.bg);
    v.code_bg_color = p.bg_tertiary;
    v.hyperlink_color = p.primary;
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.error;
    v.override_text_color = Some(p.text);
    v.weak_text_color = Some(p.text_secondary);
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(RADIUS_LG);
    let shadow_alpha = if p.dark { 110 } else { 38 };
    v.window_shadow = Shadow {
        offset: [0, 8],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(shadow_alpha),
    };
    v.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_black_alpha(shadow_alpha / 2),
    };
    v.selection.bg_fill = p.primary_soft;
    v.selection.stroke = Stroke::new(1.0, p.primary);
    v.striped = false;
    v.indent_has_left_vline = false;

    let r = CornerRadius::same(RADIUS_MD);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.bg;
    w.noninteractive.weak_bg_fill = p.bg;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    w.noninteractive.corner_radius = r;

    w.inactive.bg_fill = p.bg_tertiary;
    w.inactive.weak_bg_fill = p.bg_secondary;
    w.inactive.bg_stroke = Stroke::new(1.0, p.border);
    w.inactive.fg_stroke = Stroke::new(1.0, p.text);
    w.inactive.corner_radius = r;

    w.hovered.bg_fill = p.active;
    w.hovered.weak_bg_fill = p.hover;
    w.hovered.bg_stroke = Stroke::new(1.0, p.border.gamma_multiply(1.4));
    w.hovered.fg_stroke = Stroke::new(1.5, p.text);
    w.hovered.corner_radius = r;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = p.active;
    w.active.weak_bg_fill = p.active;
    w.active.bg_stroke = Stroke::new(1.0, p.primary);
    w.active.fg_stroke = Stroke::new(1.5, p.text);
    w.active.corner_radius = r;
    w.active.expansion = 0.0;

    w.open = w.active;
}

/// Fonts: platform UI/code fonts when available, Phosphor icons as a fallback.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();

    let try_load = |candidates: &[&str]| candidates.iter().find_map(|p| std::fs::read(p).ok());
    let ui = try_load(&[
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "/System/Library/Fonts/SFNS.ttf",
        "/usr/share/fonts/truetype/inter/Inter-Regular.ttf",
        "/usr/share/fonts/TTF/Inter-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
    ]);
    let ui_bold = try_load(&[
        "C:\\Windows\\Fonts\\seguisb.ttf",
        "/usr/share/fonts/truetype/inter/Inter-SemiBold.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-SemiBold.ttf",
    ]);
    let mono = try_load(&[
        "C:\\Windows\\Fonts\\CascadiaMono.ttf",
        "C:\\Windows\\Fonts\\consola.ttf",
        "/System/Library/Fonts/Menlo.ttc",
        "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    ]);

    if let Some(bytes) = ui {
        fonts
            .font_data
            .insert("ui".into(), FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "ui".into());
    }
    if let Some(bytes) = mono {
        fonts
            .font_data
            .insert("mono".into(), FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "mono".into());
    }

    // Semi-bold family for titles; falls back to the regular stack.
    let mut bold_stack = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if let Some(bytes) = ui_bold {
        fonts
            .font_data
            .insert("ui-bold".into(), FontData::from_owned(bytes).into());
        bold_stack.insert(0, "ui-bold".into());
    }
    fonts
        .families
        .insert(FontFamily::Name("bold".into()), bold_stack);

    // Icons: after the text fonts so letters never resolve to Phosphor ligature glyphs.
    fonts.font_data.insert(
        "phosphor".into(),
        FontData::from_static(include_bytes!("../../assets/fonts/Phosphor.ttf")).into(),
    );
    for family in [
        FontFamily::Proportional,
        FontFamily::Monospace,
        FontFamily::Name("bold".into()),
    ] {
        fonts
            .families
            .entry(family)
            .or_default()
            .push("phosphor".into());
    }
    fonts
}

pub fn bold(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name("bold".into()))
}

/// Window icon drawn procedurally: a rounded "crate" with a stacked-lines glyph.
pub fn app_icon() -> egui::IconData {
    const N: u32 = 64;
    let mut rgba = vec![0u8; (N * N * 4) as usize];
    let (bg_top, bg_bot) = ([0x17u8, 0x7d, 0xc4], [0x0bu8, 0x4f, 0x80]);
    let radius = 14.0f32;
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // Rounded-rect coverage.
            let dx = (radius - fx).max(fx - (N as f32 - radius)).max(0.0);
            let dy = (radius - fy).max(fy - (N as f32 - radius)).max(0.0);
            let d = (dx * dx + dy * dy).sqrt();
            let cov = (radius - d + 0.5).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let t = fy / N as f32;
            let mut c = [0u8; 3];
            for i in 0..3 {
                c[i] = (bg_top[i] as f32 * (1.0 - t) + bg_bot[i] as f32 * t) as u8;
            }
            // Three white bars (stacked files) with a lid line.
            let bar = |y0: f32, x0: f32, x1: f32| fy >= y0 && fy < y0 + 6.0 && fx >= x0 && fx < x1;
            if bar(17.0, 16.0, 48.0) || bar(29.0, 16.0, 42.0) || bar(41.0, 16.0, 36.0) {
                c = [255, 255, 255];
            }
            let idx = ((y * N + x) * 4) as usize;
            rgba[idx..idx + 3].copy_from_slice(&c);
            rgba[idx + 3] = (cov * 255.0) as u8;
        }
    }
    egui::IconData {
        rgba,
        width: N,
        height: N,
    }
}
