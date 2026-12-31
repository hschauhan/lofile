// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Colours, fonts and the small widgets that give LoFile its look.

use eframe::egui::*;

/// The colour of LoFile, for what is to be clicked or is switched on.
pub const VIOLET: Color32 = Color32::from_rgb(0x6D, 0x28, 0xD9);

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
    pub star: Color32,
    pub red: Color32,
    pub blue: Color32,
}

/// The colours for the theme in use.
pub fn pal(ui: &Ui) -> Pal {
    colours(ui.visuals().dark_mode)
}

fn colours(dark: bool) -> Pal {
    let c = Color32::from_rgb;
    if dark {
        Pal {
            back: c(0x13, 0x10, 0x1A),
            side: c(0x0D, 0x0B, 0x12),
            card: c(0x1E, 0x1A, 0x28),
            line: c(0x44, 0x3C, 0x55),
            text: c(0xE8, 0xE3, 0xF0),
            dim: c(0xC1, 0xB8, 0xCF),
            accent: c(0xC4, 0xA7, 0xFB),
            soft: c(0x4A, 0x24, 0x88),
            green: c(0x4A, 0xDE, 0x80),
            amber: c(0xFB, 0xBF, 0x24),
            star: c(0xFB, 0xBF, 0x24),
            red: c(0xFF, 0xB4, 0xAB),
            blue: c(0x60, 0xA5, 0xFA),
        }
    } else {
        Pal {
            back: c(0xF9, 0xF7, 0xFC),
            side: c(0xF0, 0xEC, 0xF7),
            card: Color32::WHITE,
            line: c(0xE4, 0xDE, 0xEE),
            text: c(0x1B, 0x17, 0x23),
            dim: c(0x52, 0x4A, 0x60),
            accent: c(0x6D, 0x28, 0xD9),
            soft: c(0xEA, 0xDF, 0xFC),
            green: c(0x15, 0x80, 0x3D),
            amber: c(0xB4, 0x53, 0x09),
            star: c(0xD9, 0x77, 0x06),
            red: c(0xBA, 0x1A, 0x1A),
            blue: c(0x1D, 0x4E, 0xD8),
        }
    }
}

/// Buttons: at rest, under the mouse and pressed.
const LIGHT_BUTTONS: [u32; 3] = [0xEADFFC, 0xDDCCF9, 0xCFB9F5];
const DARK_BUTTONS: [u32; 3] = [0x3B2F55, 0x493A69, 0x57467C];

fn hex(v: u32) -> Color32 {
    let [_, r, g, b] = v.to_be_bytes();
    Color32::from_rgb(r, g, b)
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
    for (theme, buttons, edge) in [
        (Theme::Light, LIGHT_BUTTONS, 0x7E7590),
        (Theme::Dark, DARK_BUTTONS, 0x9389A6),
    ] {
        let p = colours(theme == Theme::Dark);
        ctx.style_mut_of(theme, |s| {
            let [rest, hover, press] = buttons.map(hex);
            let w = &mut s.visuals.widgets;
            w.inactive.weak_bg_fill = rest;
            w.hovered.weak_bg_fill = hover;
            w.open.weak_bg_fill = hover;
            w.active.weak_bg_fill = press;
            // Plain text and buttons are as dark as the names in bold.
            for w in [
                &mut w.noninteractive,
                &mut w.inactive,
                &mut w.hovered,
                &mut w.active,
                &mut w.open,
            ] {
                w.fg_stroke.color = p.text
            }
            // Text boxes need an edge to be seen on a card.
            w.inactive.bg_stroke = Stroke::new(1.0, hex(edge));
            s.visuals.text_edit_bg_color = Some(p.back);
            s.visuals.hyperlink_color = p.accent;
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
        v.selection.bg_fill = VIOLET;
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
            .fill(VIOLET)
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
    let back = p.dim.gamma_multiply(0.55).lerp_to_gamma(VIOLET, part);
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

/// A box to tick. The one of egui is grey, also when it is ticked.
pub fn tick(ui: &mut Ui, on: &mut bool, text: &str) -> Response {
    let resp = ui.checkbox(on, text);
    if *on {
        let size = ui.spacing().icon_width;
        let c = pos2(resp.rect.left() + size / 2.0, resp.rect.center().y);
        let r = Rect::from_center_size(c, Vec2::splat(size + 1.0));
        let paint = ui.painter();
        paint.rect_filled(r, 4.0, VIOLET);
        let way = [vec2(-3.5, 0.0), vec2(-1.0, 3.0), vec2(4.0, -3.0)];
        let pen = Stroke::new(1.8, Color32::WHITE);
        paint.add(Shape::line(way.map(|d| c + d).to_vec(), pen));
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How well one colour can be read on another, from 1 to 21, as the
    /// guidelines for web pages measure it. They ask for 4.5.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |c: Color32| {
            let [r, g, b, _] = Rgba::from(c).to_array();
            0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn everything_can_be_read() {
        assert!(contrast(Color32::WHITE, Color32::BLACK) > 20.9);
        assert!(contrast(Color32::WHITE, VIOLET) >= 4.5);
        for (dark, buttons) in [(false, LIGHT_BUTTONS), (true, DARK_BUTTONS)] {
            let p = colours(dark);
            for back in [p.back, p.card] {
                for ink in [p.text, p.dim, p.accent, p.green, p.red] {
                    let c = contrast(ink, back);
                    assert!(c >= 4.5, "{ink:?} on {back:?}: {c}");
                }
            }
            for back in buttons.map(hex) {
                assert!(contrast(p.text, back) >= 4.5, "{back:?}");
            }
        }
    }
}
