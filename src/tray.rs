// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The tray icon, over the desktop's D-Bus.

use crate::art::{pixels, Mood};
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::StandardItem;
use std::sync::Arc;

/// What the user did with the icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    Open,
    Quit,
}

/// What the icon shows. It is sent only when this changes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub mood: Mood,
    pub text: String,
}

/// Called from the thread of the tray.
pub type OnEvent = Arc<dyn Fn(TrayEvent) + Send + Sync>;

/// The icon as the desktop asks for it.
struct Item {
    look: Look,
    on: OnEvent,
}

impl ksni::Tray for Item {
    fn id(&self) -> String {
        "lofile".into()
    }

    fn title(&self) -> String {
        "LoFile".into()
    }

    fn activate(&mut self, _: i32, _: i32) {
        (self.on)(TrayEvent::Open)
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: "LoFile".into(),
            description: self.look.text.clone(),
            ..Default::default()
        }
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        // Two sizes, for normal and for sharp screens.
        [24, 48]
            .map(|size| {
                let mut data = pixels(size, self.look.mood);
                // RGBA to ARGB
                data.as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .for_each(|p| p.rotate_right(1));
                ksni::Icon {
                    width: size as i32,
                    height: size as i32,
                    data,
                }
            })
            .into()
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        [(TrayEvent::Open, "Open LoFile"), (TrayEvent::Quit, "Quit")]
            .map(|(e, name)| {
                StandardItem {
                    label: name.into(),
                    activate: Box::new(move |t: &mut Self| (t.on)(e)),
                    ..Default::default()
                }
                .into()
            })
            .into()
    }
}

/// The icon. It goes away together with this.
pub struct Tray(Handle<Item>);

impl Tray {
    /// None if this desktop has no tray. With `early` the icon appears once the
    /// panel is ready.
    pub fn new(on: OnEvent, early: bool) -> Option<Tray> {
        Item {
            look: Look::default(),
            on,
        }
        .assume_sni_available(early)
        .spawn()
        .ok()
        .map(Tray)
    }

    /// Shows something new.
    pub fn set(&self, look: &Look) {
        let look = look.clone();
        self.0.update(move |t| t.look = look);
    }
}
