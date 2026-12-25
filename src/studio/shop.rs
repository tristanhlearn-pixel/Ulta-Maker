//! Free models, surfaces and skies from Poly Haven, found by plain words and put into the game with a click.
use super::{Studio, theme};
use crate::agent::find;
use bevy_egui::egui::{self, RichText, vec2};
use std::collections::HashMap;
use std::sync::{Mutex, mpsc};

#[derive(Default)]
pub struct Shop {
    pub open: bool,
    text: String,
    kind: usize,
    list: Vec<find::Found>,
    pictures: HashMap<String, egui::TextureHandle>,
    /// What is happening, or what went wrong.
    note: String,
    bad: bool,
    busy: bool,
    rx: Option<Mutex<mpsc::Receiver<News>>>,
}

enum News {
    List(Vec<find::Found>),
    Picture(String, egui::ColorImage),
    Say(String),
    Got(String),
    Failed(String),
    Over,
}

const KINDS: [(&str, &str); 4] = [("", "Everything"), ("model", "Models"), ("surface", "Surfaces"), ("sky", "Skies")];

fn start(s: &mut Shop, note: &str, work: impl FnOnce(mpsc::Sender<News>) + Send + 'static) {
    let (tx, rx) = mpsc::channel();
    (s.rx, s.busy, s.bad, s.note) = (Some(Mutex::new(rx)), true, false, note.into());
    std::thread::spawn(move || { work(tx.clone()); let _ = tx.send(News::Over); });
}

pub fn ui(s: &mut Studio, ctx: &egui::Context) {
    if !s.shop.open { return; }
    let mut got = Vec::new();
    let news: Vec<News> = s.shop.rx.as_ref().map(|r| r.lock().unwrap().try_iter().collect()).unwrap_or_default();
    for n in news {
        let h = &mut s.shop;
        match n {
            News::List(l) => { h.note = if l.is_empty() { "Nothing found. Try one plain word, such as rock, brick, chair or sunset.".into() } else { format!("{} found. All free for any use.", l.len()) }; h.list = l; }
            News::Picture(id, i) => { let t = ctx.load_texture(format!("shop {id}"), i, egui::TextureOptions::LINEAR); h.pictures.insert(id, t); }
            News::Say(t) => h.note = t,
            News::Got(t) => { h.note = t; got.push(()); }
            News::Failed(t) => { h.note = t; h.bad = true; }
            News::Over => { h.busy = false; h.rx = None; }
        }
        ctx.request_repaint();
    }
    if !got.is_empty() { s.assets.stale = true; }
    if s.shop.busy { ctx.request_repaint_after(std::time::Duration::from_millis(100)); }
    let root = s.root.clone();
    let game = s.game.clone().map(|g| s.root.join("games").join(g));
    let h = &mut s.shop;
    let (mut find_now, mut fetch) = (false, None);
    let m = egui::Modal::new(egui::Id::new("shop")).show(ctx, |ui| {
        ui.set_width(760.0);
        ui.heading("Free models, surfaces and skies");
        ui.label(RichText::new("From Poly Haven, made by artists and free for any use. Needs the internet.").color(theme::DIM));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut h.text).hint_text("What are you looking for? wooden chair, mossy rock, sunset...").desired_width(430.0));
            if h.list.is_empty() && h.text.is_empty() { r.request_focus(); }
            egui::ComboBox::from_id_salt("shop kind").width(110.0).selected_text(KINDS[h.kind].1).show_ui(ui, |ui| for (i, k) in KINDS.iter().enumerate() { ui.selectable_value(&mut h.kind, i, k.1); });
            find_now = theme::primary(ui, "Find", !h.busy) || r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !h.busy;
        });
        if !h.note.is_empty() { ui.label(RichText::new(&h.note).color(if h.bad { theme::BAD } else { theme::DIM })); }
        ui.add_space(4.0);
        egui::ScrollArea::vertical().min_scrolled_height(380.0).max_height(420.0).auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("shop grid").num_columns(4).spacing(vec2(8.0, 10.0)).show(ui, |ui| for (i, f) in h.list.iter().enumerate() {
                ui.vertical(|ui| {
                    ui.set_width(176.0);
                    let (r, _) = ui.allocate_exact_size(vec2(176.0, 120.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, 6.0, theme::PANEL);
                    if let Some(t) = h.pictures.get(&f.id) { ui.painter().image(t.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.05), egui::pos2(1.0, 0.95)), egui::Color32::WHITE); }
                    ui.add(egui::Label::new(RichText::new(&f.name).small()).truncate());
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!h.busy, egui::Button::new("Get")).clicked() { fetch = Some(f.id.clone()); }
                        let size = match (f.kind, f.size) { ("model", Some([x, y, z])) => format!("{:.1} m", x.max(y).max(z)), _ => String::new() };
                        ui.label(RichText::new(format!("{} {size}", f.kind)).small().color(theme::DIM));
                    });
                });
                if i % 4 == 3 { ui.end_row(); }
            });
        });
        ui.horizontal(|ui| if ui.add(egui::Button::new("Close").min_size(vec2(80.0, 30.0))).clicked() { h.open = false; });
    });
    if m.should_close() { h.open = false; }
    if find_now {
        let (text, kind) = (h.text.clone(), KINDS[h.kind].0);
        h.list.clear();
        start(h, "Looking...", move |tx| match find::search(&root, &text, kind, 24) {
            Ok(l) => {
                // The list first; pictures follow as they arrive.
                let again: Vec<find::Found> = l.clone();
                let _ = tx.send(News::List(l));
                let dir = root.join(".ultra/polyhaven");
                for f in again { if let Some(i) = find::thumbnail(&dir, &f) { let size = [i.width() as usize, i.height() as usize]; if tx.send(News::Picture(f.id, egui::ColorImage::from_rgba_unmultiplied(size, i.as_raw()))).is_err() { return; } } }
            }
            Err(e) => { let _ = tx.send(News::Failed(e)); }
        });
    } else if let (Some(id), Some(game)) = (fetch, game) {
        start(h, &format!("Getting {id}..."), move |tx| {
            let say = tx.clone();
            let _ = tx.send(match find::get(&root, &game, &id, "1k", &mut |t| { let _ = say.send(News::Say(t)); }) { Ok(l) => News::Got(format!("{} It is among your assets now.", l.last().cloned().unwrap_or_default())), Err(e) => News::Failed(e) });
        });
    }
}
