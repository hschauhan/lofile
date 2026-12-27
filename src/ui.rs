// Copyright (C) 2026 Himanshu Chauhan
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The window: files at the top, then the devices nearby, then the transfers.
//! When somebody wants to send something, only that question is shown.

use crate::art::Mood;
use crate::engine::{Ask, Cmd, Engine, Move, Peer, Stage, View, Wake};
use crate::files;
use crate::store::{login, Settings};
use crate::theme::*;
use crate::tray::{Look, Tray, TrayEvent};
use eframe::egui::*;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

/// How often to look whether the listed devices are still there.
const CHECK: Duration = Duration::from_secs(15);
/// A question comes up by itself, maybe right under the mouse. A click that was
/// meant for something else must not answer it.
const CALM: Duration = Duration::from_millis(800);

/// What a chooser of the desktop brings.
#[derive(Debug)]
pub enum Pick {
    /// Files to send, with the device if they shall go at once.
    Files(Option<String>, Vec<PathBuf>),
    /// The folder for received files.
    Folder(PathBuf),
    /// The chooser was closed.
    Nothing,
}

/// Which chooser to open.
#[derive(Clone, Debug, PartialEq)]
pub enum Choose {
    Files(Option<String>),
    Folder(PathBuf),
}

/// Opens a chooser. What it brings comes later.
pub type Chooser = Box<dyn Fn(Choose, Sender<Pick>)>;

/// The chooser of GTK, in a thread of its own.
pub fn gtk(wake: Wake) -> Chooser {
    Box::new(move |c, back| {
        let wake = wake.clone();
        std::thread::spawn(move || {
            let dialog = rfd::FileDialog::new();
            let got = match c {
                Choose::Files(to) => dialog
                    .set_title("Files to send")
                    .pick_files()
                    .map(|f| Pick::Files(to, f)),
                Choose::Folder(now) => dialog
                    .set_title("Folder for received files")
                    .set_directory(now)
                    .pick_folder()
                    .map(Pick::Folder),
            };
            let _ = back.send(got.unwrap_or(Pick::Nothing));
            wake()
        });
    })
}

/// The files that were chosen, and what they are together.
struct Chosen {
    paths: Vec<PathBuf>,
    /// "3 files" and their size, once all folders were looked through.
    sum: Option<(String, u64)>,
}

/// The window. What it shows comes from the thread behind it.
pub struct Gui {
    engine: Engine,
    tray: Option<Tray>,
    events: Receiver<TrayEvent>,
    chooser: Chooser,
    /// A chooser is open.
    choosing: bool,
    picks: (Sender<Pick>, Receiver<Pick>),
    sums: (Sender<Counted>, Receiver<Counted>),
    chosen: Option<Chosen>,
    settings: Settings,
    /// Where the settings are kept. None: they are not, for tests.
    pub place: Option<PathBuf>,
    /// The page with the settings, with the name while it is being typed.
    editing: Option<String>,
    /// Something went wrong here, not in the engine.
    oops: Option<String>,
    /// The newest question for which the window was opened.
    raised: u64,
    /// The question that is shown, and since when.
    asking: Option<(u64, Instant)>,
    look: Option<Look>,
    checked: Instant,
    /// The window can be seen.
    pub shown: bool,
    quitting: bool,
    /// Some desktops show the window at first, so it is hidden a few times.
    pub hide_frames: u8,
    /// Save a picture to this file after so many drawings, then end.
    #[cfg(debug_assertions)]
    pub shot: Option<(PathBuf, u32)>,
}

type Counted = (Vec<PathBuf>, String, u64);

/// What the tray icon says.
pub fn look(v: &View) -> Look {
    let going = v.moves.iter().find(|m| m.running());
    let (mood, text) = match (&v.problem, going) {
        (Some(p), _) => (Mood::Trouble, p.clone()),
        (_, Some(m)) => (Mood::Moving, format!("{}, {}", m.title, state(m))),
        _ => (Mood::Ready, "Ready to send and receive".into()),
    };
    Look { mood, text }
}

/// The whole percent, never 100 before the end.
fn percent(m: &Move) -> u64 {
    match m.total {
        0 => 0,
        t => ((m.done as f64 / t as f64 * 100.0) as u64).min(99),
    }
}

/// How a transfer is doing.
fn state(m: &Move) -> String {
    match &m.stage {
        Stage::Waiting => format!("waiting for {}", m.who),
        Stage::Moving => format!("{} %", percent(m)),
        Stage::Done if m.incoming => format!("Received from {}", m.who),
        Stage::Done => format!("Sent to {}", m.who),
        Stage::Stopped(why) => format!("{}: {why}", m.who),
    }
}

/// A small button that is only a sign.
fn sign(ui: &mut Ui, s: Sign, name: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    let p = pal(ui);
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, 8.0, p.line);
    }
    let ink = if resp.hovered() { p.text } else { p.dim };
    s.draw(ui, r.center(), ink);
    resp.widget_info(|| {
        WidgetInfo::labeled(Role::Button, true, name.to_string())
    });
    resp.on_hover_text(name)
}

/// Signs are drawn, so that they do not depend on a font.
#[derive(Clone, Copy)]
enum Sign {
    Cross,
    Gear,
    Again,
    Phone,
    Computer,
}

impl Sign {
    fn draw(self, ui: &Ui, c: Pos2, ink: Color32) {
        let paint = ui.painter();
        let pen = Stroke::new(1.8, ink);
        let turn = std::f32::consts::TAU;
        match self {
            Sign::Cross => {
                for d in [vec2(5.0, 5.0), vec2(5.0, -5.0)] {
                    paint.line_segment([c - d, c + d], pen);
                }
            }
            Sign::Gear => {
                paint.circle_stroke(c, 5.5, pen);
                for i in 0..8 {
                    let d = Vec2::angled(turn * i as f32 / 8.0);
                    let thick = Stroke::new(3.0, ink);
                    paint.line_segment([c + d * 6.0, c + d * 9.0], thick);
                }
            }
            Sign::Again => {
                let at = |i: i32| {
                    c + 7.0 * Vec2::angled(turn * (i as f32 / 40.0 - 0.05))
                };
                let arc: Vec<Pos2> = (0..=32).map(at).collect();
                let tip = arc[32];
                paint.add(Shape::line(arc, pen));
                for d in [vec2(-4.0, -4.0), vec2(-4.0, 4.0)] {
                    paint.line_segment([tip, tip + d], pen);
                }
            }
            Sign::Phone => {
                let r = Rect::from_center_size(c, vec2(12.0, 20.0));
                paint.rect_stroke(r, 3.0, pen, StrokeKind::Middle);
                paint.circle_filled(c + vec2(0.0, 6.5), 1.2, ink);
            }
            Sign::Computer => {
                let r = Rect::from_center_size(
                    c - vec2(0.0, 2.0),
                    vec2(20.0, 13.0),
                );
                paint.rect_stroke(r, 2.0, pen, StrokeKind::Middle);
                let low = c + vec2(0.0, 8.0);
                let half = vec2(12.0, 0.0);
                paint.line_segment([low - half, low + half], pen);
            }
        }
    }
}

/// One line of text that ends in "..." when there is no room.
fn short(ui: &mut Ui, text: RichText) {
    ui.add(Label::new(text).truncate());
}

/// A row: `right` keeps its room, `left` gets what remains.
fn row(ui: &mut Ui, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            right(ui);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.set_width(ui.available_width());
                left(ui)
            });
        });
    });
}

/// Two buttons, centred together.
fn two(ui: &mut Ui, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    ui.columns(2, |c| {
        c[0].with_layout(Layout::right_to_left(Align::Min), left);
        c[1].with_layout(Layout::left_to_right(Align::Min), right);
    });
}

impl Gui {
    pub fn new(
        engine: Engine,
        settings: Settings,
        tray: Option<Tray>,
        events: Receiver<TrayEvent>,
        chooser: Chooser,
    ) -> Gui {
        Gui {
            engine,
            tray,
            events,
            chooser,
            choosing: false,
            picks: channel(),
            sums: channel(),
            chosen: None,
            settings,
            place: None,
            editing: None,
            oops: None,
            raised: 0,
            asking: None,
            look: None,
            checked: Instant::now(),
            shown: true,
            quitting: false,
            hide_frames: 0,
            #[cfg(debug_assertions)]
            shot: None,
        }
    }

    /// Whether there is an icon to come back from.
    pub fn has_tray(&self) -> bool {
        self.tray.is_some()
    }

    fn choose(&mut self, c: Choose) {
        if !self.choosing {
            self.choosing = true;
            (self.chooser)(c, self.picks.0.clone())
        }
    }

    /// Adds files to the chosen ones, and counts them beside the window:
    /// folders can be large.
    pub fn take(&mut self, ctx: &Context, more: Vec<PathBuf>) {
        let mut paths = self.chosen.take().map_or(vec![], |c| c.paths);
        for p in more {
            if !paths.contains(&p) {
                paths.push(p)
            }
        }
        if paths.is_empty() {
            return;
        }
        self.chosen = Some(Chosen {
            paths: paths.clone(),
            sum: None,
        });
        let (back, ctx) = (self.sums.0.clone(), ctx.clone());
        std::thread::spawn(move || {
            let (all, _) = files::collect(&paths);
            let title = files::title(all.iter().map(|i| i.name.as_str()));
            let bytes = all.iter().map(|i| i.size).sum();
            let _ = back.send((paths, title, bytes));
            ctx.request_repaint()
        });
    }

    fn send_to(&mut self, peer: &str) {
        match self.chosen.take() {
            Some(c) => self.engine.send(Cmd::Send(peer.into(), c.paths)),
            None => self.choose(Choose::Files(Some(peer.into()))),
        }
    }

    fn change(&mut self, s: Settings) {
        if s == self.settings {
            return;
        }
        if let Some(at) = &self.place {
            if let Err(e) = s.save(at) {
                self.oops = Some(format!("The settings were not saved: {e}"))
            }
        }
        self.settings = s.clone();
        self.engine.send(Cmd::Change(s))
    }

    /// What has come in since the last drawing.
    fn gather(&mut self, ctx: &Context) {
        while let Ok(p) = self.picks.1.try_recv() {
            self.choosing = false;
            match p {
                Pick::Files(Some(to), paths) => {
                    self.engine.send(Cmd::Send(to, paths))
                }
                Pick::Files(None, paths) => self.take(ctx, paths),
                Pick::Folder(folder) => self.change(Settings {
                    folder,
                    ..self.settings.clone()
                }),
                Pick::Nothing => {}
            }
        }
        while let Ok((paths, title, bytes)) = self.sums.1.try_recv() {
            // Only if nothing was added in the meantime.
            if let Some(c) = &mut self.chosen {
                if c.paths == paths {
                    c.sum = Some((title, bytes))
                }
            }
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        let dropped: Vec<PathBuf> = dropped
            .into_iter()
            .map(|f| f.path().to_path_buf())
            .filter(|p| p.is_absolute())
            .collect();
        if !dropped.is_empty() {
            self.take(ctx, dropped)
        }
    }

    /// The whole window.
    pub fn draw(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.gather(&ctx);
        let v = self.engine.view();
        let back = pal(ui).back;
        // The list has its scroll bar in the margin.
        let list = v.asks.is_empty() && self.editing.is_none();
        let margin = Margin {
            right: if list { 4 } else { 18 },
            ..Margin::same(18)
        };
        Frame::new().fill(back).inner_margin(margin).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            if let Some(a) = v.asks.first() {
                return self.question(ui, a);
            }
            if self.editing.is_some() {
                return self.options(ui);
            }
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.set_max_width(ui.available_width() - 14.0);
                self.top(ui);
                if let Some(p) = v.problem.as_ref().or(self.oops.as_ref()) {
                    let red = pal(ui).red;
                    ui.label(RichText::new(p).color(red));
                }
                self.drop_area(ui);
                ui.add_space(8.0);
                self.nearby(ui, &v);
                if !v.moves.is_empty() {
                    ui.add_space(8.0);
                    for m in &v.moves {
                        self.transfer(ui, m)
                    }
                }
            });
        });
    }

    fn top(&mut self, ui: &mut Ui) {
        let name = format!("You are {}", self.settings.name);
        let mut open = false;
        row(
            ui,
            |ui| {
                let dim = pal(ui).dim;
                short(ui, RichText::new(name).color(dim).size(13.0))
            },
            |ui| open = sign(ui, Sign::Gear, "Settings").clicked(),
        );
        if open {
            self.editing = Some(self.settings.name.clone())
        }
    }

    fn drop_area(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        let over = ui.input(|i| !i.raw.hovered_files.is_empty());
        let (mut choose, mut clear) = (false, false);
        let inner = Frame::new()
            .fill(if over { p.soft } else { p.card })
            .corner_radius(14)
            .inner_margin(22)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    let big = |t: String| {
                        RichText::new(t).font(bold(20.0)).color(p.text)
                    };
                    match &self.chosen {
                        None => {
                            ui.label(big("Drop files here".into()));
                            ui.add_space(4.0);
                            choose = ui.button("Choose files").clicked();
                        }
                        Some(c) => {
                            let (title, size) = match &c.sum {
                                Some((t, n)) => (t.clone(), files::size(*n)),
                                None => ("Counting...".into(), " ".to_string()),
                            };
                            short(ui, big(title));
                            dim(ui, size);
                            ui.add_space(4.0);
                            two(
                                ui,
                                |ui| choose = ui.button("Add more").clicked(),
                                |ui| clear = ui.button("Clear").clicked(),
                            );
                        }
                    }
                });
            });
        // A broken line says: something can be put here.
        let r = inner.response.rect.shrink(1.0);
        let ink = if over { p.accent } else { p.dim };
        let edge = [
            r.left_top() + vec2(14.0, 0.0),
            r.right_top() - vec2(14.0, 0.0),
            r.right_top() + vec2(0.0, 14.0),
            r.right_bottom() - vec2(0.0, 14.0),
            r.right_bottom() - vec2(14.0, 0.0),
            r.left_bottom() + vec2(14.0, 0.0),
            r.left_bottom() - vec2(0.0, 14.0),
            r.left_top() + vec2(0.0, 14.0),
        ];
        for side in edge.as_chunks::<2>().0 {
            let pen = Stroke::new(1.2, ink);
            ui.painter().extend(Shape::dashed_line(side, pen, 6.0, 5.0));
        }
        if choose {
            self.choose(Choose::Files(None))
        }
        if clear {
            self.chosen = None
        }
    }

    fn nearby(&mut self, ui: &mut Ui, v: &View) {
        let mut again = false;
        row(
            ui,
            |ui| {
                ui.label(RichText::new("Nearby").font(bold(16.0)));
            },
            |ui| {
                if v.searching {
                    ui.add_sized([32.0, 32.0], Spinner::new().size(16.0));
                } else {
                    again = sign(ui, Sign::Again, "Search again").clicked()
                }
            },
        );
        if again {
            self.engine.send(Cmd::Search)
        }
        if v.peers.is_empty() {
            return dim(
                ui,
                match v.searching {
                    true => "Looking for devices...",
                    false => {
                        "Nobody yet. Open LocalSend on the other device, in \
                         the same network."
                    }
                },
            );
        }
        let mut to = None;
        for Peer { id, name, phone } in &v.peers {
            card(ui, |ui| {
                let left = |ui: &mut Ui| {
                    let (r, _) = ui
                        .allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                    let s = if *phone { Sign::Phone } else { Sign::Computer };
                    s.draw(ui, r.center(), pal(ui).accent);
                    short(ui, RichText::new(name).size(15.0))
                };
                row(ui, left, |ui| {
                    if primary(ui, "Send").clicked() {
                        to = Some(id.clone())
                    }
                })
            });
        }
        if let Some(to) = to {
            self.send_to(&to)
        }
    }

    fn transfer(&mut self, ui: &mut Ui, m: &Move) {
        let p = pal(ui);
        let (mut open, mut again) = (false, false);
        let mut away = false;
        card(ui, |ui| {
            let left = |ui: &mut Ui| {
                ui.vertical(|ui| {
                    short(ui, RichText::new(&m.title).font(bold(14.0)));
                    let ink = match m.stage {
                        Stage::Done => p.green,
                        Stage::Stopped(_) => p.red,
                        _ => p.dim,
                    };
                    let text = match m.stage {
                        Stage::Waiting => format!("Waiting for {}", m.who),
                        Stage::Moving => {
                            let way = if m.incoming { "from" } else { "to" };
                            format!("{way} {}, {} %", m.who, percent(m))
                        }
                        _ => state(m),
                    };
                    short(ui, RichText::new(text).color(ink).size(13.0));
                });
            };
            row(ui, left, |ui| {
                let name = if m.running() { "Cancel" } else { "Remove" };
                away = sign(ui, Sign::Cross, name).clicked();
                match m.stage {
                    Stage::Done if m.incoming => {
                        open = ui.button("Open folder").clicked()
                    }
                    Stage::Stopped(_) if !m.incoming => {
                        again = ui.button("Try again").clicked()
                    }
                    _ => {}
                }
            });
            if m.stage == Stage::Moving {
                let part = m.done as f32 / m.total.max(1) as f32;
                let size = vec2(ui.available_width(), 6.0);
                let (r, _) = ui.allocate_exact_size(size, Sense::hover());
                ui.painter().rect_filled(r, 3.0, p.line);
                let mut done = r;
                done.set_width(r.width() * part.min(1.0));
                ui.painter().rect_filled(done, 3.0, p.accent);
            }
        });
        if away {
            self.engine.send(Cmd::Drop(m.id))
        }
        if open {
            self.open_folder()
        }
        if again {
            // The files are chosen again. The device may be another one.
            self.chosen = None;
            self.take(ui.ctx(), m.paths.clone());
            self.engine.send(Cmd::Drop(m.id))
        }
    }

    fn open_folder(&mut self) {
        let run = std::process::Command::new("xdg-open")
            .arg(&self.settings.folder)
            .spawn();
        match run {
            // Somebody has to wait for it, or it stays as a zombie.
            Ok(mut c) => {
                std::thread::spawn(move || c.wait());
            }
            Err(e) => self.oops = Some(format!("xdg-open: {e}")),
        }
    }

    /// Somebody wants to send something.
    fn question(&mut self, ui: &mut Ui, a: &Ask) {
        let since = match self.asking {
            Some((id, since)) if id == a.id => since,
            _ => Instant::now(),
        };
        self.asking = Some((a.id, since));
        let calm = since.elapsed() >= CALM;
        if !calm {
            ui.ctx().request_repaint_after(CALM)
        }
        let folder = self.settings.folder.file_name();
        let folder = folder.unwrap_or_default().to_string_lossy();
        let mut answer = None;
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() / 2.0 - 110.0).max(0.0));
            let big = RichText::new(format!("{} wants to send", a.from));
            ui.add(Label::new(big.size(17.0)).wrap());
            let what = RichText::new(&a.title).font(bold(22.0));
            ui.add(Label::new(what).wrap());
            dim(ui, format!("{}, to {folder}", files::size(a.bytes)));
            ui.add_space(18.0);
            let (mut no, mut yes) = (false, false);
            if !calm {
                ui.disable()
            }
            two(
                ui,
                |ui| no = ui.button("Decline").clicked(),
                |ui| yes = primary(ui, "Accept").clicked(),
            );
            if no || yes {
                answer = Some(yes)
            }
        });
        if let Some(yes) = answer {
            self.engine.send(Cmd::Answer(a.id, yes));
            // Not once more, for a second click before the engine is done.
            self.engine
                .view
                .lock()
                .unwrap()
                .asks
                .retain(|b| b.id != a.id);
        }
    }

    fn options(&mut self, ui: &mut Ui) {
        let Some(mut name) = self.editing.take() else {
            return;
        };
        let (mut done, mut folder) = (false, false);
        ui.label(RichText::new("Settings").font(bold(20.0)));
        ui.add_space(8.0);
        card(ui, |ui| {
            let l = ui.label("Name that others see");
            ui.add(
                TextEdit::singleline(&mut name)
                    .char_limit(40)
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(l.id);
            ui.add_space(8.0);
            ui.label("Received files go to");
            let at = self.settings.folder.display().to_string();
            row(
                ui,
                |ui| short(ui, RichText::new(at).color(pal(ui).dim)),
                |ui| folder = ui.button("Change").clicked(),
            );
            ui.add_space(8.0);
            let mut on = login::is_on();
            if ui.checkbox(&mut on, "Start in the tray at login").changed() {
                if let Err(e) = login::set(on) {
                    self.oops = Some(format!("Start at login: {e}"))
                }
            }
        });
        ui.add_space(8.0);
        done |= primary(ui, "Done").clicked();
        done |= ui.input(|i| i.key_pressed(Key::Escape));
        if folder {
            self.choose(Choose::Folder(self.settings.folder.clone()))
        }
        if !done {
            self.editing = Some(name);
            return;
        }
        let name = files::line(name.trim());
        if !name.is_empty() {
            self.change(Settings {
                name,
                ..self.settings.clone()
            })
        }
    }

    fn show(&mut self, ctx: &Context) {
        self.hide_frames = 0;
        self.shown = true;
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }
}

impl eframe::App for Gui {
    /// Runs also while the window is hidden: tray icon, questions, closing.
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let v = self.engine.view();
        let look = look(&v);
        if self.look.as_ref() != Some(&look) {
            if let Some(t) = &self.tray {
                t.set(&look)
            }
            self.look = Some(look);
        }
        if self.hide_frames > 0 {
            self.hide_frames -= 1;
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            ctx.request_repaint();
        }
        while let Ok(e) = self.events.try_recv() {
            match e {
                TrayEvent::Open => {
                    self.engine.send(Cmd::Search);
                    self.show(ctx)
                }
                TrayEvent::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
        // A question brings the window up, once.
        let newest = v.asks.iter().map(|a| a.id).max().unwrap_or(0);
        if newest > self.raised {
            self.raised = newest;
            self.show(ctx);
            let urgent = UserAttentionType::Critical;
            ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(
                urgent,
            ));
        }
        if self.shown {
            if self.checked.elapsed() >= CHECK {
                self.checked = Instant::now();
                self.engine.send(Cmd::Check)
            }
            ctx.request_repaint_after(CHECK)
        }
        // With a tray icon, closing the window only hides it.
        if ctx.input(|i| i.viewport().close_requested())
            && !self.quitting
            && self.tray.is_some()
        {
            self.shown = false;
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }
        #[cfg(debug_assertions)]
        self.take_shot(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.draw(ui)
    }
}

#[cfg(debug_assertions)]
impl Gui {
    /// Saves a picture of this window only, for checking the look.
    fn take_shot(&mut self, ctx: &Context) {
        let Some((path, left)) = &mut self.shot else {
            return;
        };
        ctx.request_repaint();
        if *left == 0 {
            return;
        }
        *left -= 1;
        if *left > 0 {
            return;
        }
        let (path, again) = (path.clone(), ctx.clone());
        self.quitting = true;
        ctx.send_viewport_cmd(ViewportCommand::Screenshot(
            ScreenshotCallback::new(move |i| {
                let px: Vec<u8> =
                    i.pixels().iter().flat_map(|c| c.to_array()).collect();
                let [w, h] = i.resolution().map(|n| n as u32);
                let kind = image::ColorType::Rgba8;
                if let Err(e) = image::save_buffer(path, &px, w, h, kind) {
                    eprintln!("lofile: {e}")
                }
                again.send_viewport_cmd(ViewportCommand::Close);
            }),
        ));
    }
}
