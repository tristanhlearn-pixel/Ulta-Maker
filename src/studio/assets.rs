//! The asset browser and the file editor. Every asset is a text file, so editing one is editing its
//! text, with a picture of the result beside it.
use super::{Act, Studio, theme, worker::Job};
use base64::Engine as _;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use egui::{Color32, FontId, RichText, text::LayoutJob, vec2};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Folder, what one is called, and whether it can be drawn on its own.
pub const KINDS: [(&str, &str, bool); 14] = [
    ("models", "Model", true), ("materials", "Material", true), ("textures", "Texture", true), ("fx", "Effect", true), ("prefabs", "Prefab", true), ("scripts", "Script", false), ("scenes", "Scene", false),
    ("post", "Screen effect", false), ("sounds", "Sound", true), ("anims", "Animation", false), ("terrains", "Terrain", false), ("brains", "Behaviour", false), ("feel", "Game feel", false), ("lib", "Shared code", false),
];

#[derive(Clone)]
pub struct Item {
    pub kind: &'static str,
    pub name: String,
    pub file: PathBuf,
    /// In the game, not the shared library.
    pub own: bool,
}

impl Item {
    pub fn id(&self) -> String {
        format!("{}/{}", self.kind, self.name)
    }
}

#[derive(Default)]
pub struct Browser {
    pub stale: bool,
    pub kind: usize,
    pub find: String,
    pub items: Vec<Item>,
}

/// What a drag from the browser carries.
#[derive(Clone)]
pub struct Drag(pub String);

pub struct Tab {
    pub id: String,
    pub path: PathBuf,
    pub own: bool,
    pub text: String,
    disk: String,
    /// The file changed while there were unsaved edits here.
    theirs: Option<String>,
    pub shot: Option<egui::TextureHandle>,
    pub note: Option<(String, bool)>,
    pub busy: bool,
    /// Numbers the asset can be tried with, straight from its `params` or `uniforms`.
    pub knobs: Vec<(String, f64, f64)>,
}

impl Tab {
    pub fn dirty(&self) -> bool {
        self.text != self.disk
    }
    pub fn save(&mut self) -> Result<(), String> {
        std::fs::write(&self.path, &self.text).map_err(|e| format!("Could not save {}: {e}", self.id))?;
        self.disk = self.text.clone();
        self.theirs = None;
        Ok(())
    }
    /// Takes over changes made elsewhere, unless that would lose what was typed here.
    pub fn reread(&mut self) {
        let Ok(t) = std::fs::read_to_string(&self.path) else { return };
        if t == self.disk { return; }
        if self.dirty() && t != self.text { self.theirs = Some(t.clone()); } else { self.text = t.clone(); }
        self.disk = t;
    }
    fn kind(&self) -> &str {
        self.id.split('/').next().unwrap_or("")
    }
    fn draws(&self) -> bool {
        KINDS.iter().any(|k| k.0 == self.kind() && k.2)
    }
}

pub fn scan(root: &Path, game: &str) -> Vec<Item> {
    fn walk(base: &Path, d: &Path, kind: &'static str, own: bool, out: &mut Vec<Item>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() { walk(base, &p, kind, own, out); continue; }
            if p.extension().is_none_or(|x| x != "luau") { continue; }
            let name = p.strip_prefix(base).unwrap().with_extension("").to_string_lossy().replace('\\', "/");
            if !name.ends_with(".edits") && !out.iter().any(|i: &Item| i.kind == kind && i.name == name) { out.push(Item { kind, name, file: p, own }); }
        }
    }
    let mut v = Vec::new();
    for (k, ..) in KINDS {
        let (a, b) = (root.join("games").join(game).join(k), root.join("library").join(k));
        walk(&a, &a, k, true, &mut v);
        walk(&b, &b, k, false, &mut v);
    }
    v.sort_by(|a, b| b.own.cmp(&a.own).then_with(|| a.name.cmp(&b.name)));
    v
}

pub fn open(s: &mut Studio, id: &str) {
    if let Some(i) = s.tabs.iter().position(|t| t.id == id) { s.tab = i + 1; return; }
    let Some(g) = &s.game else { return };
    if s.assets.items.iter().all(|i| i.id() != id) { s.assets.items = scan(&s.root, g); }
    let Some(i) = s.assets.items.iter().find(|i| i.id() == id) else { s.toast(format!("{id} was not found"), false); return };
    let text = match std::fs::read_to_string(&i.file) { Ok(t) => t, Err(e) => { let m = format!("{id}: {e}"); s.toast(m, false); return; } };
    let t = Tab { id: id.into(), path: i.file.clone(), own: i.own, disk: text.clone(), text, theirs: None, shot: None, note: None, busy: false, knobs: vec![] };
    s.tabs.push(t);
    s.tab = s.tabs.len();
    preview(s, s.tab - 1);
}

/// Asks the second engine for a picture of an open file.
pub fn preview(s: &mut Studio, i: usize) {
    let (Some(g), Some(t)) = (s.game.clone(), s.tabs.get_mut(i)) else { return };
    if !t.draws() { return; }
    t.busy = true;
    let mut a = json!({"game": g, "asset": t.id});
    if t.knobs.iter().any(|k| k.1 != k.2) { a["params"] = Value::Object(t.knobs.iter().filter(|k| k.1 != k.2).map(|k| (k.0.clone(), json!(k.1))).collect()); }
    match t.kind() {
        "models" | "prefabs" => { a["thumb"] = json!(true); a["size"] = json!([900, 700]); }
        "fx" => { a["frames"] = json!(6); a["size"] = json!([420, 340]); }
        "materials" => a["size"] = json!([960, 640]),
        _ => {}
    }
    let id = format!("tab {}", t.id);
    s.worker.send(Job { id, op: "look", args: a, urgent: true });
}

fn thumb(s: &mut Studio, id: &str) -> Option<egui::TextureHandle> {
    if let Some(t) = s.thumbs.get(id) { return t.clone().or_else(|| s.old_thumbs.get(id).cloned()); }
    s.thumbs.insert(id.into(), None);
    let g = s.game.clone()?;
    let mut a = json!({"game": g, "asset": id, "thumb": true, "size": [240, 180]});
    if id.starts_with("textures/") { a["size"] = json!([480, 166]); }
    if id.starts_with("fx/") { a["frames"] = json!(3); a["seconds"] = json!(1.5); a["distance"] = json!(6.0); }
    s.worker.send(Job { id: id.into(), op: "look", args: a, urgent: false });
    s.old_thumbs.get(id).cloned()
}

/// The game's files have changed, so pictures of them are drawn again; those of the library stay.
pub fn outdate(s: &mut Studio) {
    let Some(g) = &s.game else { return };
    let dir = s.root.join("games").join(g);
    let list: Vec<String> = s.thumbs.keys().filter(|k| !k.starts_with("game ") && dir.join(format!("{k}.luau")).is_file()).cloned().collect();
    for k in list { if let Some(t) = s.thumbs.remove(&k).flatten() { s.old_thumbs.insert(k, t); } }
}

fn texture(ctx: &egui::Context, name: &str, b: &[u8]) -> Option<egui::TextureHandle> {
    let i = image::load_from_memory(b).ok()?.to_rgba8();
    let c = egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i);
    Some(ctx.load_texture(name, c, egui::TextureOptions::LINEAR))
}

/// Loads a picture from disk once and remembers it, or remembers that there is none.
pub fn file_picture(s: &mut Studio, ctx: &egui::Context, key: String, files: &[PathBuf]) -> Option<egui::TextureHandle> {
    if let Some(t) = s.thumbs.get(&key) { return t.clone(); }
    let t = files.iter().find_map(|f| std::fs::read(f).ok()).and_then(|b| texture(ctx, &key, &b));
    s.thumbs.insert(key, t.clone());
    t
}

/// Where a game's picture for the start page is kept when it does not bring its own.
pub fn cover(root: &Path, game: &str) -> PathBuf {
    root.join(".ultra/covers").join(format!("{game}.jpg"))
}

/// Takes finished pictures from the second engine.
pub fn collect(mut ctx: EguiContexts, mut s: ResMut<Studio>) {
    let got: Vec<(String, Value)> = s.worker.done.lock().unwrap().try_iter().collect();
    if got.is_empty() { return; }
    let Ok(ctx) = ctx.ctx_mut() else { return };
    for (id, v) in got {
        let bytes = v["images"][0].as_str().and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok());
        let pic = bytes.as_ref().and_then(|b| texture(ctx, &id, b));
        let text = v["text"].as_str().unwrap_or_default().trim().to_string();
        let bad = v["error"] == true || text.contains("ERROR ");
        if let Some(t) = id.strip_prefix("tab ") {
            let Some(t) = s.tabs.iter_mut().find(|x| x.id == t) else { continue };
            t.busy = false;
            // Keep the last good picture while an error is being fixed.
            if let Some(p) = pic { t.shot = Some(p); }
            t.note = (!text.is_empty()).then(|| if bad { (text, true) } else { (facts(&text), false) });
        } else if let Some(g) = id.strip_prefix("game ") {
            if let Some(b) = bytes.filter(|_| !bad) {
                let f = cover(&s.root, g);
                let _ = std::fs::create_dir_all(f.parent().unwrap());
                let _ = std::fs::write(f, b);
                s.thumbs.insert(id, pic);
            }
        } else {
            s.thumbs.insert(id, pic);
        }
    }
}

/// Turns a model's description, `{tris = 1200, size = vec3(1, 2, 3), ...}`, into a sentence.
fn facts(t: &str) -> String {
    let after = |k: &str| t.split_once(k).map(|(_, r)| r);
    let num = |r: &str| r.chars().take_while(|c| c.is_ascii_digit()).collect::<String>();
    let (Some(n), Some(z)) = (after("tris = "), after("size = vec3(")) else { return t.into() };
    let size: Vec<String> = z.split(')').next().unwrap_or("").split(',').map(|v| format!("{:.2}", v.trim().parse::<f32>().unwrap_or(0.0))).collect();
    let lods = after("lods = {").map_or(1, |r| r.split('}').next().unwrap_or("").split(',').count());
    format!("{} triangles, {} levels of detail\n{} m", num(n), lods, size.join(" x "))
}

const STARTERS: &str = "docs/starters";

/// Writes a first version of a new asset, which already works, and returns its id.
pub fn create(root: &Path, game: &str, kind: &str, name: &str) -> Result<String, String> {
    if name.is_empty() || !name.split('/').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')) { return Err("Use letters, digits, _ and - (and / for folders)".into()); }
    let f = root.join("games").join(game).join(kind).join(format!("{name}.luau"));
    if f.exists() { return Err(format!("{kind}/{name} already exists")); }
    let text = std::fs::read_to_string(root.join(STARTERS).join(format!("{kind}.luau"))).map_err(|e| format!("{STARTERS}/{kind}.luau: {e}"))?;
    std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(&f, text)).map_err(|e| e.to_string())?;
    Ok(format!("{kind}/{name}"))
}

pub fn browser(s: &mut Studio, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
    if s.assets.stale {
        s.assets.stale = false;
        s.assets.items = scan(&s.root, s.game.as_deref().unwrap_or(""));
    }
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut s.assets.find).hint_text("Find an asset").desired_width(150.0));
        for (i, (k, ..)) in std::iter::once(("all", "", false)).chain(KINDS).enumerate() {
            let n = if i == 0 { "all".to_string() } else { k.to_string() };
            if ui.selectable_label(s.assets.kind == i, n).clicked() { s.assets.kind = i; }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let k = KINDS[s.assets.kind.saturating_sub(1)];
            if ui.button("Free assets").on_hover_text("Find free models, surfaces and skies online").clicked() { s.shop.open = true; }
            if ui.button("+ New").clicked() { s.new_asset = Some(super::NewAsset { kind: k.0, name: String::new(), error: String::new() }); }
        });
    });
    ui.add_space(2.0);
    let find = s.assets.find.to_lowercase();
    let kind = s.assets.kind.checked_sub(1).map(|i| KINDS[i].0);
    let list: Vec<Item> = s.assets.items.iter().filter(|i| kind.is_none_or(|k| k == i.kind) && (find.is_empty() || i.id().to_lowercase().contains(&find))).cloned().collect();
    let cell = vec2(112.0, 108.0);
    let cols = ((ui.available_width() + 6.0) / (cell.x + 6.0)).floor().max(1.0) as usize;
    egui::ScrollArea::vertical().id_salt("assets").auto_shrink(false).show_rows(ui, cell.y, list.len().div_ceil(cols), |ui, rows| {
        for r in rows {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for i in list.iter().skip(r * cols).take(cols) { tile(s, ui, i, cell, acts); }
            });
        }
    });
    if list.is_empty() { ui.label(RichText::new("Nothing here yet. Press + New, or ask your AI for it.").color(theme::DIM)); }
}

fn tile(s: &mut Studio, ui: &mut egui::Ui, i: &Item, size: egui::Vec2, acts: &mut Vec<Act>) {
    let id = i.id();
    let (rect, r) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    let info = KINDS.iter().find(|k| k.0 == i.kind).unwrap();
    let pic = egui::Rect::from_min_size(rect.min, vec2(size.x, 80.0));
    let p = ui.painter().clone();
    p.rect_filled(rect, 6.0, if r.hovered() { Color32::from_rgb(48, 50, 58) } else { theme::BG });
    let t = if info.2 && i.kind != "sounds" { thumb(s, &id) } else { None };
    match t {
        Some(t) if i.kind == "textures" => {
            // The sheet shows colour, normal and surface side by side; the first says most.
            let uv = egui::Rect::from_min_max(egui::pos2(0.015, 0.05), egui::pos2(0.325, 0.95));
            ui.painter().add(egui::epaint::RectShape::filled(pic, 6.0, Color32::WHITE).with_texture(t.id(), uv));
        }
        Some(t) => theme::cover(ui, pic, &t, 6),
        None => { p.text(pic.center(), egui::Align2::CENTER_CENTER, info.1, FontId::proportional(12.0), theme::DIM); }
    }
    let name = i.name.rsplit('/').next().unwrap_or(&i.name);
    let short: String = if name.chars().count() > 16 { name.chars().take(15).chain(['…']).collect() } else { name.into() };
    p.text(egui::pos2(rect.min.x + 7.0, rect.max.y - 14.0), egui::Align2::LEFT_CENTER, short, FontId::proportional(12.0), if i.own { theme::TEXT } else { theme::DIM });
    r.dnd_set_drag_payload(Drag(id.clone()));
    if r.dragged() && let Some(c) = ui.ctx().pointer_interact_pos() {
        let l = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, r.id));
        l.text(c + vec2(12.0, 0.0), egui::Align2::LEFT_CENTER, name, FontId::proportional(13.0), theme::ACCENT);
    }
    if r.double_clicked() { acts.push(match i.kind { "scenes" => Act::Scene(i.name.clone()), "models" if i.own => Act::OpenModel(i.name.clone()), _ => Act::Edit(id.clone()) }); }
    let r = r.on_hover_text(format!("{id}\n{}\nDouble click to open{}", if i.own { "This game" } else { "Shared library" }, if ["models", "prefabs", "fx", "materials"].contains(&i.kind) { ", drag into the scene to use" } else { "" }));
    r.context_menu(|ui| {
        if ui.button("Open").clicked() { acts.push(Act::Edit(id.clone())); ui.close(); }
        if i.kind == "models" && i.own && ui.button("Open as text").clicked() { acts.push(Act::Edit(id.clone())); ui.close(); }
        if ["models", "prefabs"].contains(&i.kind) && ui.button("Add to scene").clicked() { acts.push(Act::Drop(id.clone(), None)); ui.close(); }
        if i.kind == "materials" && ui.add_enabled(s.selected.is_some(), egui::Button::new("Put on selection")).clicked() { acts.push(material(&i.name)); ui.close(); }
        if !i.own && ui.button("Copy into this game").clicked() { acts.push(Act::Own(id.clone())); ui.close(); }
        if ui.button("Copy name").clicked() { ui.ctx().copy_text(i.name.clone()); ui.close(); }
    });
}

pub fn material(name: &str) -> Act {
    Act::Field("material".into(), json!(name), format!("e:material({})", super::edits::quote(name)))
}

/// Copies a library asset into the game, where it can be changed without touching other games.
pub fn own(s: &mut Studio, id: &str) {
    let Some(g) = s.game.clone() else { return };
    let to = s.root.join("games").join(&g).join(format!("{id}.luau"));
    let r = std::fs::create_dir_all(to.parent().unwrap()).and_then(|_| std::fs::copy(s.root.join("library").join(format!("{id}.luau")), &to));
    if let Err(e) = r { s.toast(format!("Could not copy {id}: {e}"), false); return; }
    s.assets.items = scan(&s.root, &g);
    if let Some(i) = s.tabs.iter().position(|t| t.id == id) { s.tabs.remove(i); }
    open(s, id);
}

pub fn editor(s: &mut Studio, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
    let i = s.tab - 1;
    let Some(t) = s.tabs.get_mut(i) else { return };
    let mut again = false;
    let id = t.id.clone();
    if t.draws() {
        egui::Panel::right("preview").default_size(440.0).size_range(240.0..=900.0).resizable(true).show(ui, |ui| {
            ui.horizontal(|ui| {
                theme::title(ui, "Preview");
                if t.busy { ui.spinner(); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| if ui.button("Draw again").clicked() { again = true; });
            });
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                match &t.shot {
                    Some(p) => { let z = p.size_vec2(); let k = (ui.available_width() / z.x).min(1.5); ui.image((p.id(), z * k)); }
                    None => { ui.add_space(20.0); ui.label(RichText::new(if t.busy { "Drawing..." } else { "No picture yet" }).color(theme::DIM)); }
                }
                if !t.knobs.is_empty() {
                    ui.add_space(6.0);
                    theme::title(ui, "Try values");
                    for (k, v, d) in &mut t.knobs {
                        ui.horizontal(|ui| {
                            let span = if *d == 0.0 { 1.0 } else { d.abs() * 3.0 };
                            let lo = if *d < 0.0 { -span } else { 0.0 };
                            let whole = d.fract() == 0.0 && d.abs() >= 2.0;
                            let mut sl = egui::Slider::new(v, lo..=span).max_decimals(3);
                            if whole { sl = sl.step_by(1.0); }
                            let r = ui.add(sl);
                            if r.drag_stopped() || r.lost_focus() { again = true; }
                            ui.label(k.as_str());
                        });
                    }
                }
                if let Some((n, bad)) = &t.note { ui.add_space(6.0); ui.label(RichText::new(n).monospace().small().color(if *bad { theme::BAD } else { theme::DIM })); }
            });
        });
    }
    if t.kind() == "models" && t.own && super::modeler::is_ours(&t.text) {
        let (dirty, name) = (t.dirty(), t.id["models/".len()..].to_string());
        ui.horizontal(|ui| {
            if theme::primary(ui, "Shape by hand", !dirty) { acts.push(Act::Model(name)); }
            ui.label(RichText::new(if dirty { "Save first" } else { "This model was made in the modelling view" }).color(theme::DIM));
        });
    }
    if !t.own {
        ui.horizontal(|ui| {
            ui.label(RichText::new("This comes from the shared library.").color(theme::DIM));
            if ui.button("Make a copy for this game").clicked() { acts.push(Act::Own(id.clone())); }
        });
    }
    if let Some(o) = t.theirs.clone() {
        ui.horizontal(|ui| {
            ui.label(RichText::new("This file was changed outside the editor.").color(theme::WARN));
            if ui.button("Use that version").clicked() { t.text = o; t.theirs = None; }
            if ui.button("Keep mine").clicked() { t.theirs = None; }
        });
    }
    let own = t.own;
    let bad_line = t.note.as_ref().filter(|n| n.1).and_then(|n| line_of(&n.0, &id));
    egui::ScrollArea::both().id_salt(("code", i)).auto_shrink(false).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            let n = t.text.lines().count().max(1) + t.text.ends_with('\n') as usize;
            let mut job = LayoutJob::default();
            for l in 1..=n { job.append(&format!("{l:>4}\n"), 0.0, egui::TextFormat { font_id: FontId::monospace(13.0), color: if bad_line == Some(l) { theme::BAD } else { Color32::from_rgb(82, 86, 97) }, ..Default::default() }); }
            ui.add_space(2.0);
            ui.vertical(|ui| { ui.add_space(4.0); ui.add(egui::Label::new(job).selectable(false).extend()); });
            let mut lay = |ui: &egui::Ui, b: &dyn egui::TextBuffer, _w: f32| ui.fonts_mut(|f| f.layout_job(colour(b.as_str())));
            ui.add(egui::TextEdit::multiline(&mut t.text).code_editor().interactive(own).frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(4, 4))).desired_width(f32::INFINITY).min_size(ui.available_size()).layouter(&mut lay));
        });
    });
    if again { preview(s, i); }
}

/// Finds `models/x:12:` or `models/x.luau:12:` in an error.
fn line_of(e: &str, id: &str) -> Option<usize> {
    let r = &e[e.find(id)? + id.len()..];
    let r = r.strip_prefix(".luau").unwrap_or(r).strip_prefix(':')?;
    r.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok()
}

const WORDS: [&str; 44] = ["and", "break", "continue", "do", "else", "elseif", "end", "false", "for", "function", "if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while", "let", "var", "fn", "const", "loop", "switch", "case", "discard", "struct", "f32", "u32", "i32", "bool", "vec2", "vec3", "vec4", "mat3x3", "mat4x4", "self", "world", "geo", "type"];

/// Colours Luau, and the WGSL inside its long strings.
pub fn colour(src: &str) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    let b = src.as_bytes();
    let mut i = 0;
    let mut long = false;
    let mut put = |t: &str, c: Color32| job.append(t, 0.0, egui::TextFormat { font_id: FontId::monospace(13.0), color: c, ..Default::default() });
    let (word, num, text, note, call) = (Color32::from_rgb(240, 146, 88), Color32::from_rgb(222, 190, 120), Color32::from_rgb(152, 195, 121), Color32::from_rgb(105, 112, 127), Color32::from_rgb(110, 178, 235));
    while i < b.len() {
        let s = i;
        let c = b[i];
        // Long brackets hold shader code, which deserves colours of its own.
        if src[i..].starts_with("[[") || src[i..].starts_with("]]") { long = c == b'['; i += 2; put(&src[s..i], text); continue; }
        if src[i..].starts_with("--") || (long && src[i..].starts_with("//")) {
            if src[i..].starts_with("--[[") { i = src[i..].find("]]").map_or(b.len(), |n| i + n + 2); } else { i = src[i..].find('\n').map_or(b.len(), |n| i + n); }
            put(&src[s..i], note);
        } else if (c == b'"' || c == b'\'' || c == b'`') && !long {
            i += 1;
            while i < b.len() && b[i] != c && b[i] != b'\n' { i += if b[i] == b'\\' { 2 } else { 1 }; }
            i = (i + 1).min(b.len());
            while !src.is_char_boundary(i) { i += 1; }
            put(&src[s..i], text);
        } else if c.is_ascii_digit() {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'.') { i += 1; }
            put(&src[s..i], num);
        } else if c.is_ascii_alphabetic() || c == b'_' {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') { i += 1; }
            let w = &src[s..i];
            put(w, if WORDS.contains(&w) { word } else if b.get(i) == Some(&b'(') { call } else { theme::TEXT });
        } else {
            i += src[i..].chars().next().map_or(1, char::len_utf8);
            put(&src[s..i], theme::TEXT);
        }
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colouring_keeps_every_character() {
        for t in ["", "local a = \"é\\\"", "x = [[ let a = 1.0; // hi ]] --[[ open", "'\\é' `", "🙂 -- é\n\"\\"] { assert_eq!(colour(t).text, t); }
        assert_eq!(line_of("ERROR models/a.luau:12: oops", "models/a"), Some(12));
        assert_eq!(line_of("ERROR materials/a: bad", "materials/a"), None);
    }
}
