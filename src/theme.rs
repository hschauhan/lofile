// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Colours, fonts and the small widgets that give LoFile its look.

use eframe::egui::*;

/// The colour of LoFile.
pub const ROSE: Color32 = Color32::from_rgb(0xBE, 0x18, 0x5D);

/// The colours of the light or the dark theme.
pub struct Pal {
    pub back: Color32,
    pub side: Color32,
    pub card: Color32,
    pub line: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub soft: Color32,
    pub green: Color32,
    pub amber: Color32,
    pub red: Color32,
    pub blue: Color32,
}

/// The colours for the theme in use.
pub fn pal(ui: &Ui) -> Pal {
    let c = Color32::from_rgb;
    if ui.visuals().dark_mode {
        Pal {
            back: c(0x12, 0x16, 0x1E),
            side: c(0x0D, 0x12, 0x14),
            card: c(0x1B, 0x21, 0x2C),
            line: c(0x2D, 0x36, 0x46),
            text: c(0xEC, 0xF3, 0xF4),
            dim: c(0x9E, 0xAB, 0xC0),
            accent: c(0xF9, 0xA8, 0xD4),
            soft: c(0x4A, 0x1A, 0x33),
            green: c(0x4A, 0xDE, 0x80),
            amber: c(0xFB, 0xBF, 0x24),
            red: c(0xF8, 0x71, 0x71),
            blue: c(0x60, 0xA5, 0xFA),
        }
    } else {
        Pal {
            back: c(0xF6, 0xF8, 0xFC),
            side: c(0xE9, 0xF1, 0xF2),
            card: Color32::WHITE,
            line: c(0xDD, 0xE4, 0xEF),
            text: c(0x16, 0x1F, 0x30),
            dim: c(0x55, 0x61, 0x76),
            accent: c(0xBE, 0x18, 0x5D),
            soft: c(0xFC, 0xE7, 0xF3),
            green: c(0x15, 0x80, 0x3D),
            amber: c(0xB4, 0x53, 0x09),
            red: c(0xB9, 0x1C, 0x1C),
            blue: c(0x1D, 0x4E, 0xD8),
        }
    }
}

/// The bold font.
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

/// Fonts, colours and distances. Called once, before the first drawing.
pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    // The fonts are part of the program, so that it looks the same everywhere.
    let mut add = |name: &str, data: &'static [u8]| {
        fonts.font_data.insert(
            name.into(),
            std::sync::Arc::new(FontData::from_static(data)),
        );
    };
    add(
        "noto",
        include_bytes!("../assets/fonts/NotoSans-Regular.ttf"),
    );
    add(
        "noto-bold",
        include_bytes!("../assets/fonts/NotoSans-Bold.ttf"),
    );
    let others = fonts.families[&FontFamily::Proportional].clone();
    fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, "noto".into());
    let mut b = vec!["noto-bold".to_string()];
    b.extend(others);
    fonts.families.insert(FontFamily::Name("bold".into()), b);
    ctx.set_fonts(fonts);
    ctx.options_mut(|o| o.fallback_theme = Theme::Light);
    // Buttons: at rest, under the mouse and pressed.
    ctx.style_mut_of(Theme::Light, |s| {
        let c = Color32::from_rgb;
        let w = &mut s.visuals.widgets;
        (
            w.inactive.weak_bg_fill,
            w.hovered.weak_bg_fill,
            w.active.weak_bg_fill,
        ) = (
            c(0xE8, 0xED, 0xF6),
            c(0xDA, 0xE3, 0xF2),
            c(0xC9, 0xD6, 0xEC),
        );
        w.open.weak_bg_fill = c(0xDA, 0xE3, 0xF2);
    });
    ctx.style_mut_of(Theme::Dark, |s| {
        let c = Color32::from_rgb;
        let w = &mut s.visuals.widgets;
        (
            w.inactive.weak_bg_fill,
            w.hovered.weak_bg_fill,
            w.active.weak_bg_fill,
        ) = (
            c(0x2B, 0x35, 0x47),
            c(0x36, 0x43, 0x59),
            c(0x41, 0x50, 0x6A),
        );
        w.open.weak_bg_fill = c(0x36, 0x43, 0x59);
    });
    // Text boxes need an edge to be seen on a card.
    for (theme, back, edge) in [
        (Theme::Light, [0xF6, 0xF8, 0xFC], [0xA3, 0xB0, 0xC6]),
        (Theme::Dark, [0x12, 0x16, 0x1E], [0x55, 0x64, 0x80]),
    ] {
        ctx.style_mut_of(theme, |s| {
            let c = |v: [u8; 3]| Color32::from_rgb(v[0], v[1], v[2]);
            s.visuals.text_edit_bg_color = Some(c(back));
            s.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, c(edge));
        });
    }
    // Plain text is as dark as the names in bold.
    for (theme, ink) in [
        (Theme::Light, [0x16, 0x1F, 0x30]),
        (Theme::Dark, [0xEC, 0xF1, 0xFA]),
    ] {
        let [r, g, b] = ink;
        ctx.style_mut_of(theme, |s| {
            s.visuals.widgets.noninteractive.fg_stroke.color =
                Color32::from_rgb(r, g, b)
        });
    }
    ctx.all_styles_mut(|s| {
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.0));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.0));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(12.0));
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(14.0, 7.0);
        s.spacing.interact_size.y = 32.0;
        s.interaction.selectable_labels = false;
        let v = &mut s.visuals;
        for w in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.corner_radius = CornerRadius::same(8);
        }
        v.selection.bg_fill = ROSE;
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    });
}

/// A box with round corners that holds things that belong together.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = pal(ui);
    Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.line))
        .corner_radius(14)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A small, quiet line of text.
pub fn dim(ui: &mut Ui, text: impl Into<String>) {
    let p = pal(ui);
    ui.label(RichText::new(text).color(p.dim).size(13.0));
}

/// The main button of a card.
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        Button::new(RichText::new(text).color(Color32::WHITE).font(bold(14.0)))
            .fill(ROSE)
            .corner_radius(9),
    )
}

/// A switch for on and off.
pub fn switch(ui: &mut Ui, on: bool, name: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(46.0, 26.0), Sense::click());
    resp.widget_info(|| {
        WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), on, name)
    });
    let part = ui.ctx().animate_bool(resp.id, on);
    let p = pal(ui);
    let back = p.dim.gamma_multiply(0.55).lerp_to_gamma(ROSE, part);
    ui.painter().rect_filled(r, 13.0, back);
    let x = lerp(r.left() + 13.0..=r.right() - 13.0, part);
    ui.painter()
        .circle_filled(pos2(x, r.center().y), 10.0, Color32::WHITE);
    if resp.has_focus() {
        ui.painter().rect_stroke(
            r.expand(2.0),
            15.0,
            Stroke::new(1.5, p.accent),
            StrokeKind::Outside,
        );
    }
    resp
}
