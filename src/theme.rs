// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Colours, fonts and the small widgets that give LoFile its look.

use eframe::egui::*;

/// The colour of LocalSend: all others here are from the same palette, which
/// Material makes from teal, #009688.
pub const GREEN: Color32 = Color32::from_rgb(0x00, 0x6A, 0x60);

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
            back: c(0x0E, 0x15, 0x13),
            side: c(0x09, 0x0F, 0x0E),
            card: c(0x1A, 0x21, 0x20),
            line: c(0x3F, 0x49, 0x47),
            text: c(0xDD, 0xE4, 0xE1),
            dim: c(0xBE, 0xC9, 0xC6),
            accent: c(0x82, 0xD5, 0xC8),
            soft: c(0x00, 0x50, 0x48),
            green: c(0x4A, 0xDE, 0x80),
            amber: c(0xFB, 0xBF, 0x24),
            red: c(0xFF, 0xB4, 0xAB),
            blue: c(0x60, 0xA5, 0xFA),
        }
    } else {
        Pal {
            back: c(0xF4, 0xFB, 0xF8),
            side: c(0xE9, 0xEF, 0xED),
            card: Color32::WHITE,
            line: c(0xDD, 0xE4, 0xE1),
            text: c(0x16, 0x1D, 0x1C),
            dim: c(0x3F, 0x49, 0x47),
            accent: c(0x00, 0x6A, 0x60),
            soft: c(0xCC, 0xE8, 0xE2),
            green: c(0x15, 0x80, 0x3D),
            amber: c(0xB4, 0x53, 0x09),
            red: c(0xBA, 0x1A, 0x1A),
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
            c(0xCC, 0xE8, 0xE2),
            c(0xB9, 0xDD, 0xD5),
            c(0xA6, 0xD1, 0xC8),
        );
        w.open.weak_bg_fill = c(0xB9, 0xDD, 0xD5);
    });
    ctx.style_mut_of(Theme::Dark, |s| {
        let c = Color32::from_rgb;
        let w = &mut s.visuals.widgets;
        (
            w.inactive.weak_bg_fill,
            w.hovered.weak_bg_fill,
            w.active.weak_bg_fill,
        ) = (
            c(0x33, 0x4B, 0x47),
            c(0x3E, 0x5A, 0x55),
            c(0x4A, 0x69, 0x63),
        );
        w.open.weak_bg_fill = c(0x3E, 0x5A, 0x55);
    });
    // Text boxes need an edge to be seen on a card.
    for (theme, back, edge) in [
        (Theme::Light, [0xF4, 0xFB, 0xF8], [0x6F, 0x79, 0x77]),
        (Theme::Dark, [0x0E, 0x15, 0x13], [0x89, 0x93, 0x90]),
    ] {
        ctx.style_mut_of(theme, |s| {
            let c = |v: [u8; 3]| Color32::from_rgb(v[0], v[1], v[2]);
            s.visuals.text_edit_bg_color = Some(c(back));
            s.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, c(edge));
        });
    }
    // Plain text is as dark as the names in bold.
    for (theme, ink) in [
        (Theme::Light, [0x16, 0x1D, 0x1C]),
        (Theme::Dark, [0xDD, 0xE4, 0xE1]),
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
        v.selection.bg_fill = GREEN;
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
            .fill(GREEN)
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
    let back = p.dim.gamma_multiply(0.55).lerp_to_gamma(GREEN, part);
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
