//! The start page, and the dialogs that sit on top of either page.
use super::{Act, Exporting, NewGame, Page, Progress, Studio, assets, theme};
use crate::export::{self, Target};
use bevy_egui::egui::{self, Align2, Color32, FontId, RichText, vec2};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, SystemTime};

pub struct Card {
    pub name: String,
    pub title: String,
    scenes: usize,
    changed: Option<SystemTime>,
}

/// Every game, the one worked on last first.
pub fn cards(root: &Path) -> Vec<Card> {
    let mut v: Vec<Card> = crate::agent::games(root).into_iter().map(|g| {
        let src = std::fs::read_to_string(root.join("games").join(&g).join("game.luau")).unwrap_or_default();
        // Reading the title out of the text avoids starting a game to list it.
        let title = src.split_once("title").and_then(|(_, r)| r.trim_start().strip_prefix('=')).and_then(|r| r.trim_start().strip_prefix('"')).and_then(|r| r.split_once('"')).map(|(t, _)| t.to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| g.clone());
        Card { scenes: crate::agent::scenes(root, &g).len(), changed: crate::agent::newest_file(root, &g), title, name: g }
    }).collect();
    v.sort_by(|a, b| b.changed.cmp(&a.changed).then_with(|| a.name.cmp(&b.name)));
    v
}

fn ago(t: Option<SystemTime>) -> String {
    let s = t.and_then(|t| t.elapsed().ok()).map_or(0, |d| d.as_secs());
    let (n, w) = match s { 0..=59 => return "just now".into(), 60..=3599 => (s / 60, "minute"), 3600..=86399 => (s / 3600, "hour"), _ => (s / 86400, "day") };
    format!("{n} {w}{} ago", if n == 1 { "" } else { "s" })
}

/// Shows a folder or a file in the system's file manager.
pub fn reveal(p: &Path) {
    let (cmd, args): (&str, Vec<std::ffi::OsString>) = if cfg!(windows) {
        ("explorer", if p.is_dir() { vec![p.into()] } else { let mut a = std::ffi::OsString::from("/select,"); a.push(p); vec![a] })
    } else if cfg!(target_os = "macos") {
        ("open", if p.is_dir() && p.extension().is_none() { vec![p.into()] } else { vec!["-R".into(), p.into()] })
    } else {
        ("xdg-open", vec![if p.is_dir() { p.into() } else { p.parent().unwrap_or(p).into() }])
    };
    if let Err(e) = std::process::Command::new(cmd).args(args).spawn() { eprintln!("could not open the file manager: {e}"); }
}

pub fn ui(s: &mut Studio, full: &mut egui::Ui, acts: &mut Vec<Act>) {
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::BG).inner_margin(egui::Margin::symmetric(44, 30))).show(full, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("ULTRA").size(30.0).strong().color(Color32::WHITE));
            ui.label(RichText::new("MAKER").size(30.0).color(theme::ACCENT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::primary(ui, "New game", true) { s.new_game = Some(NewGame { name: String::new(), template: "empty".into(), error: String::new() }); }
                if ui.add(egui::Button::new("Open folder").min_size(vec2(90.0, 30.0))).clicked() { reveal(&s.root); }
                let n = s.connect.on.iter().filter(|c| c.2).count();
                if ui.add(egui::Button::new(if n > 0 { format!("AI connected ({n})") } else { "Connect an AI".into() }).min_size(vec2(110.0, 30.0))).on_hover_text("Let Claude, Codex, Cursor and others build in Ultra Maker from anywhere on this computer").clicked() { s.connect.refresh(&s.root); s.connect.open = true; }
            });
        });
        ui.label(RichText::new(s.root.display().to_string()).color(theme::DIM).small());
        ui.add_space(18.0);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let gap = 18.0;
            let cols = ((ui.available_width() + gap) / (300.0 + gap)).floor().max(1.0);
            let w = ((ui.available_width() + gap) / cols - gap).min(400.0);
            let names: Vec<(String, String, usize, Option<SystemTime>)> = s.games.iter().map(|c| (c.name.clone(), c.title.clone(), c.scenes, c.changed)).collect();
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            for row in names.chunks(cols as usize) {
                ui.horizontal(|ui| for (name, title, n, t) in row { card(s, ui, w, name, title, *n, *t, acts); });
            }
            if names.is_empty() { ui.label(RichText::new("No games yet. Press New game to make the first one.").color(theme::DIM)); }
        });
    });
}

/// The dialog that introduces the engine to the AI programs on this computer.
pub struct Connect {
    pub open: bool,
    /// Place in the list of programs, whether it is installed, whether it is connected.
    pub on: Vec<(usize, bool, bool)>,
    said: Vec<(usize, String, bool)>,
}

impl Connect {
    pub fn new(root: &Path) -> Connect {
        let mut c = Connect { open: false, on: vec![], said: vec![] };
        c.refresh(root);
        c
    }
    fn refresh(&mut self, root: &Path) {
        self.on = crate::connect::clients().iter().enumerate().map(|(i, c)| (i, c.installed(), c.connected(root))).collect();
    }
}

pub fn connecting(s: &mut Studio, ctx: &egui::Context) {
    if !s.connect.open { return; }
    let (root, list) = (s.root.clone(), crate::connect::clients());
    let c = &mut s.connect;
    let mut again = false;
    let m = egui::Modal::new("connect".into()).show(ctx, |ui| {
        ui.set_width(520.0);
        ui.heading("Connect an AI");
        ui.label(RichText::new("Adds Ultra Maker to the program's own list of tools (MCP). From then on you can ask it to build here, whatever folder it runs in, and with this window open or closed.").color(theme::DIM));
        ui.add_space(8.0);
        for (i, installed, on) in c.on.clone() {
            let p = &list[i];
            egui::Frame::NONE.fill(theme::BG).corner_radius(6).inner_margin(8).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(p.name).strong().color(if installed { Color32::WHITE } else { theme::DIM }));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if on { ui.label(RichText::new("Connected").color(theme::GOOD)); }
                        else if installed { if theme::primary(ui, "Connect", true) {
                            c.said.retain(|x| x.0 != i);
                            c.said.push(match p.connect(&root) { Ok(()) => (i, format!("Done. {}.", p.after), true), Err(e) => (i, e, false) });
                            again = true;
                        } } else { ui.label(RichText::new("not found on this computer").color(theme::DIM).small()); }
                    });
                });
                for (_, t, ok) in c.said.iter().filter(|x| x.0 == i) { ui.label(RichText::new(t).color(if *ok { theme::GOOD } else { theme::BAD }).small()); }
            });
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Copy settings for another program").on_hover_text("Any program that speaks MCP can use this").clicked() { ui.ctx().copy_text(crate::connect::snippet(&root)); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| if ui.add(egui::Button::new("Close").min_size(vec2(80.0, 30.0))).clicked() { c.open = false; });
        });
    });
    if m.should_close() { c.open = false; }
    if again { c.refresh(&root); }
}

#[allow(clippy::too_many_arguments)]
fn card(s: &mut Studio, ui: &mut egui::Ui, w: f32, name: &str, title: &str, scenes: usize, t: Option<SystemTime>, acts: &mut Vec<Act>) {
    let h = w * 0.5625;
    let (rect, r) = ui.allocate_exact_size(vec2(w, h + 62.0), egui::Sense::click());
    let hot = r.hovered();
    ui.painter().rect(rect, 10.0, if hot { Color32::from_rgb(44, 46, 53) } else { theme::PANEL }, egui::Stroke::new(1.0, if hot { theme::ACCENT } else { theme::LINE }), egui::StrokeKind::Inside);
    let pic = egui::Rect::from_min_size(rect.min + vec2(1.0, 1.0), vec2(w - 2.0, h));
    let files = [s.root.join("games").join(name).join("cover.jpg"), assets::cover(&s.root, name)];
    match assets::file_picture(s, ui.ctx(), format!("game {name}"), &files) {
        Some(t) => theme::cover(ui, pic, &t, 9),
        None => {
            // A colour of its own until it has been opened once and has a picture.
            let hue = name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)) % 360;
            ui.painter().rect_filled(pic, 9.0, egui::ecolor::Hsva::new(hue as f32 / 360.0, 0.45, 0.05, 1.0));
            ui.painter().text(pic.center(), Align2::CENTER_CENTER, title.chars().next().unwrap_or('?').to_uppercase().to_string(), FontId::proportional(64.0), egui::ecolor::Hsva::new(hue as f32 / 360.0, 0.5, 0.4, 1.0).into());
        }
    }
    let at = egui::pos2(rect.min.x + 14.0, pic.max.y + 21.0);
    ui.painter().text(at, Align2::LEFT_CENTER, title, FontId::proportional(16.0), Color32::WHITE);
    ui.painter().text(at + vec2(0.0, 20.0), Align2::LEFT_CENTER, format!("{scenes} scene{}  ·  changed {}", if scenes == 1 { "" } else { "s" }, ago(t)), FontId::proportional(12.0), theme::DIM);
    if r.clicked() { acts.push(Act::Open(name.into())); }
    r.on_hover_cursor(egui::CursorIcon::PointingHand).context_menu(|ui| {
        if ui.button("Open").clicked() { acts.push(Act::Open(name.into())); ui.close(); }
        if ui.button("Export...").clicked() { start_export(s, name); ui.close(); }
        if ui.button("Show files").clicked() { reveal(&s.root.join("games").join(name)); ui.close(); }
    });
}

pub fn start_export(s: &mut Studio, game: &str) {
    if s.exporting.as_ref().is_some_and(|e| e.rx.is_some()) { return; }
    s.exporting = Some(Exporting { game: game.into(), pick: Target::ALL.map(|t| t == Target::here()), lines: vec![], done: None, rx: None });
}

/// Templates in the workspace with a line about each.
fn templates(root: &Path) -> Vec<(String, &'static str)> {
    let mut v: Vec<(String, &'static str)> = std::fs::read_dir(root.join("templates")).into_iter().flatten().flatten().filter(|e| e.path().join("game.luau").is_file()).map(|e| {
        let n = e.file_name().to_string_lossy().into_owned();
        let t = match n.as_str() { "empty" => "A floor, a light and nothing in the way", "fps" => "First person: moving, aiming, shooting, targets", "topdown" => "From above: a hero, enemies, waves", "openworld" => "A large landscape to run across", _ => "" };
        (n, t)
    }).collect();
    v.sort_by_key(|t| (t.0 != "empty", t.0.clone()));
    v
}

pub fn dialogs(s: &mut Studio, ctx: &egui::Context, acts: &mut Vec<Act>) {
    if let Some(mut n) = s.new_game.take() {
        let mut keep = true;
        let m = egui::Modal::new(egui::Id::new("new game")).show(ctx, |ui| {
            ui.set_width(430.0);
            ui.heading("New game");
            ui.add_space(6.0);
            let r = ui.add(egui::TextEdit::singleline(&mut n.name).hint_text("Name").desired_width(f32::INFINITY));
            if n.error.is_empty() && n.name.is_empty() { r.request_focus(); }
            ui.add_space(4.0);
            for (t, about) in templates(&s.root) {
                let on = n.template == t;
                let b = egui::Button::new(RichText::new(format!("{t}\n{about}"))).selected(on).min_size(vec2(ui.available_width(), 44.0));
                if ui.add(b).clicked() { n.template = t; }
            }
            if !n.error.is_empty() { ui.label(RichText::new(&n.error).color(theme::BAD)); }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if theme::primary(ui, "Create", !n.name.trim().is_empty()) || (enter && !n.name.trim().is_empty()) {
                    let id: String = n.name.trim().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '-' }).collect();
                    let id = id.trim_matches('-').to_string();
                    let r = crate::agent::new_game(&s.root, &id, &n.template, Some(n.name.trim()));
                    match r { Ok(_) => { acts.push(Act::Open(id)); keep = false; } Err(e) => n.error = e }
                }
                if ui.add(egui::Button::new("Cancel").min_size(vec2(80.0, 30.0))).clicked() { keep = false; }
            });
        });
        if keep && !m.should_close() { s.new_game = Some(n); }
    }
    if let Some(mut n) = s.new_asset.take() {
        let mut keep = true;
        let m = egui::Modal::new(egui::Id::new("new asset")).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.heading("New asset");
            egui::ComboBox::from_id_salt("kind").selected_text(assets::KINDS.iter().find(|k| k.0 == n.kind).unwrap().1).width(200.0).show_ui(ui, |ui| for (k, t, _) in assets::KINDS { ui.selectable_value(&mut n.kind, k, t); });
            let r = ui.add(egui::TextEdit::singleline(&mut n.name).hint_text("Name, such as crate or doors/steel").desired_width(f32::INFINITY));
            if n.name.is_empty() && n.error.is_empty() { r.request_focus(); }
            if !n.error.is_empty() { ui.label(RichText::new(&n.error).color(theme::BAD)); }
            ui.horizontal(|ui| {
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if theme::primary(ui, "Create", !n.name.is_empty()) || enter {
                    match assets::create(&s.root, s.game.as_deref().unwrap_or(""), n.kind, n.name.trim()) { Ok(id) => { acts.push(Act::Edit(id)); keep = false; } Err(e) => n.error = e }
                }
                if n.kind == "models" && ui.add_enabled(!n.name.is_empty(), egui::Button::new("Shape by hand").min_size(vec2(110.0, 30.0))).on_hover_text("Form it yourself, face by face").clicked() {
                    match assets::create(&s.root, s.game.as_deref().unwrap_or(""), n.kind, n.name.trim()) {
                        Ok(_) => { let f = s.root.join("games").join(s.game.as_deref().unwrap_or("")).join("models").join(format!("{}.luau", n.name.trim())); let _ = std::fs::write(f, super::modeler::starter()); acts.push(Act::Model(n.name.trim().into())); keep = false; }
                        Err(e) => n.error = e,
                    }
                }
                if ui.add(egui::Button::new("Cancel").min_size(vec2(80.0, 30.0))).clicked() { keep = false; }
            });
        });
        if keep && !m.should_close() { s.new_asset = Some(n); }
    }
    if s.keeping {
        egui::Modal::new(egui::Id::new("keep")).show(ctx, |ui| {
            ui.set_width(400.0);
            ui.heading("Keep what you changed while playing?");
            ui.label(RichText::new("The scene starts over after a game. These changes would go with it.").color(theme::DIM));
            ui.add_space(6.0);
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| for t in &mut s.tried { ui.checkbox(&mut t.on, &t.text); });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if theme::primary(ui, "Keep these", s.tried.iter().any(|t| t.on)) { acts.push(Act::Keep(true)); }
                if ui.add(egui::Button::new("Throw away").min_size(vec2(100.0, 30.0))).clicked() { acts.push(Act::Keep(false)); }
            });
        });
    }
    if let Some(a) = s.leave.clone() {
        let m = egui::Modal::new(egui::Id::new("leave")).show(ctx, |ui| {
            ui.set_width(330.0);
            ui.heading("Save your changes?");
            ui.label(RichText::new("Changes made in the scene or in open files have not been saved.").color(theme::DIM));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if theme::primary(ui, "Save", true) { acts.push(Act::Save); acts.push(a.clone()); s.leave = None; }
                if ui.add(egui::Button::new("Don't save").min_size(vec2(90.0, 30.0))).clicked() { acts.push(Act::Forget); acts.push(a.clone()); s.leave = None; }
                if ui.add(egui::Button::new("Cancel").min_size(vec2(80.0, 30.0))).clicked() { s.leave = None; }
            });
        });
        if m.should_close() { s.leave = None; }
    }
    export_dialog(s, ctx);
    if let Some((t, good, at)) = &s.toast {
        let age = at.elapsed().as_secs_f32();
        if age > if *good { 1.8 } else { 5.0 } { s.toast = None; } else {
            egui::Area::new(egui::Id::new("toast")).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -34.0)).order(egui::Order::Tooltip).interactable(false).show(ctx, |ui| {
                egui::Frame::popup(ui.style()).inner_margin(egui::Margin::symmetric(16, 9)).show(ui, |ui| ui.label(RichText::new(t).color(if *good { theme::GOOD } else { theme::BAD })));
            });
        }
    }
    let _ = Page::Hub;
}

fn export_dialog(s: &mut Studio, ctx: &egui::Context) {
    let Some(mut e) = s.exporting.take() else { return };
    let mut over = false;
    if let Some(rx) = &e.rx {
        for p in rx.lock().unwrap().try_iter().collect::<Vec<_>>() { match p { Progress::Say(l) => e.lines.push(l), Progress::Done(r) => { e.done = Some(r); over = true; } } }
    }
    if over { e.rx = None; }
    let mut keep = true;
    let m = egui::Modal::new(egui::Id::new("export")).show(ctx, |ui| {
        ui.set_width(440.0);
        ui.heading(format!("Export {}", e.game));
        ui.add_space(4.0);
        if let Some(d) = &e.done {
            match d {
                Ok(f) => {
                    ui.label(RichText::new("Done. These run on their own, with nothing to install:").color(theme::GOOD));
                    for p in f { ui.horizontal(|ui| { ui.label(p.file_name().unwrap_or_default().to_string_lossy()); ui.label(RichText::new(size(p)).color(theme::DIM)); }); }
                    ui.horizontal(|ui| { if theme::primary(ui, "Show files", true) && let Some(p) = f.first() { reveal(p); } if ui.add(egui::Button::new("Close").min_size(vec2(80.0, 30.0))).clicked() { keep = false; } });
                }
                Err(t) => {
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| ui.label(RichText::new(t).color(theme::BAD)));
                    if ui.button("Close").clicked() { keep = false; }
                }
            }
        } else if e.rx.is_some() {
            ui.horizontal(|ui| { ui.spinner(); ui.label(e.lines.last().map_or("Starting", String::as_str)); });
            ui.label(RichText::new("Every scene is built once, so the first start is quick for players.").color(theme::DIM));
        } else {
            for (i, t) in Target::ALL.into_iter().enumerate() {
                let has = export::player(&s.root, t).is_some();
                let label = match t { Target::Windows => "Windows   one .exe file", Target::Mac => "Mac   one application", Target::Linux => "Linux   one file" };
                ui.add_enabled(has, egui::Checkbox::new(&mut e.pick[i], label)).on_disabled_hover_text("The player for this system comes with the full download of Ultra Maker");
                if !has { e.pick[i] = false; }
            }
            if Target::ALL.iter().any(|t| export::player(&s.root, *t).is_none()) { ui.label(RichText::new("The others need the full download of Ultra Maker, which carries the programs for every system.").color(theme::DIM).small()); }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if theme::primary(ui, "Export", e.pick.contains(&true)) {
                    let (tx, rx) = mpsc::channel();
                    let (root, game) = (s.root.clone(), e.game.clone());
                    let t: Vec<Target> = Target::ALL.into_iter().zip(e.pick).filter(|p| p.1).map(|p| p.0).collect();
                    std::thread::spawn(move || {
                        let r = export::run(&root, &game, &t, None, &mut |l| { let _ = tx.send(Progress::Say(l.into())); });
                        let _ = tx.send(Progress::Done(r));
                    });
                    e.rx = Some(Mutex::new(rx));
                }
                if ui.add(egui::Button::new("Cancel").min_size(vec2(80.0, 30.0))).clicked() { keep = false; }
            });
        }
    });
    // A running export finishes in any case, so its window stays until then.
    if e.rx.is_some() { ctx.request_repaint_after(Duration::from_millis(100)); }
    if (keep && !m.should_close()) || e.rx.is_some() { s.exporting = Some(e); }
}

fn size(p: &PathBuf) -> String {
    std::fs::metadata(p).ok().filter(|m| m.is_file()).map_or(String::new(), |m| format!("{:.0} MB", m.len() as f64 / 1e6))
}
