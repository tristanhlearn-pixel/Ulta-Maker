//! Shows behaviour while it runs: the states of a brain or an animator as boxes, the rules between them as
//! arrows, what is going on now lit up, and the last decisions with their reasons.
use super::{Act, Bottom, Page, Studio, theme, value};
use bevy::prelude::*;
use bevy_egui::egui::{self, Color32, RichText, pos2, vec2};
use serde_json::Value;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Logic {
    list: Vec<Value>,
    read: Option<Instant>,
    /// The entry shown when nothing is selected in the scene.
    pick: usize,
}

/// Reads what everything is thinking, a few times a second and only while somebody looks.
pub fn refresh(world: &mut World) {
    let s = world.resource::<Studio>();
    if s.page != Page::Edit || s.bottom != Bottom::Logic || s.logic.read.is_some_and(|t| t.elapsed() < Duration::from_millis(120)) { return; }
    let v = value(world, "return world._logic()").unwrap_or(Value::Null);
    let mut s = world.resource_mut::<Studio>();
    s.logic.list = v.as_array().cloned().unwrap_or_default();
    s.logic.read = Some(Instant::now());
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

pub fn ui(s: &mut Studio, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
    if s.logic.list.is_empty() {
        ui.label(RichText::new("Nothing here makes decisions. Brains (brains/), animation state machines and scripts show up as soon as the scene has them.").color(theme::DIM));
        return;
    }
    ui.ctx().request_repaint_after(Duration::from_millis(120));
    // A click in the scene leads here too.
    let chosen = s.selected.map(|e| e.to_bits().to_string());
    if let Some(i) = chosen.as_ref().and_then(|c| s.logic.list.iter().position(|l| text(l, "id") == c)) && text(&s.logic.list[s.logic.pick.min(s.logic.list.len() - 1)], "id") != chosen.as_deref().unwrap_or("") { s.logic.pick = i; }
    s.logic.pick = s.logic.pick.min(s.logic.list.len() - 1);
    let full = ui.available_rect_before_wrap();
    let (a, rest) = full.split_left_right_at_x(full.left() + 220.0);
    let (b, c) = rest.split_left_right_at_x(rest.right() - (rest.width() * 0.36).clamp(180.0, 380.0));
    let part = |ui: &mut egui::Ui, r: egui::Rect, f: &mut dyn FnMut(&mut egui::Ui)| { let mut u = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(vec2(6.0, 0.0)))); u.set_clip_rect(ui.clip_rect().intersect(r)); f(&mut u); };
    let mut pick = s.logic.pick;
    part(ui, a, &mut |ui| { egui::ScrollArea::vertical().id_salt("thinkers").auto_shrink(false).show(ui, |ui| for (i, l) in s.logic.list.iter().enumerate() {
        let r = ui.add(egui::Button::selectable(i == pick, format!("{} {}", text(l, "key"), text(l, "name"))).min_size(vec2(ui.available_width(), 21.0)).right_text(RichText::new(text(l, "state")).small().color(theme::ACCENT)));
        if r.clicked() { pick = i; if let Some(e) = text(l, "id").parse().ok().and_then(Entity::try_from_bits) && s.fly { acts.push(Act::Select(Some(e))); } }
    }); });
    s.logic.pick = pick;
    let l = &s.logic.list[pick];
    part(ui, b, &mut |ui| graph(l, ui));
    part(ui, c, &mut |ui| { egui::ScrollArea::vertical().id_salt("reasons").auto_shrink(false).show(ui, |ui| {
        if !text(l, "state").is_empty() { ui.label(RichText::new(format!("{} for {:.1} s", text(l, "state"), l["since"].as_f64().unwrap_or(0.0))).strong().color(Color32::WHITE)); }
        for h in l["log"].as_array().into_iter().flatten().rev() {
            let why = text(h, "why");
            ui.add(egui::Label::new(RichText::new(format!("{:.1} s ago  {} > {}{}", h["ago"].as_f64().unwrap_or(0.0), text(h, "from"), text(h, "to"), if why.is_empty() { String::new() } else { format!("  because: {why}") })).small()).wrap());
        }
        ui.add_space(4.0);
        for v in l["values"].as_array().into_iter().flatten() { ui.label(RichText::new(format!("{} = {}", v[0].as_str().unwrap_or(""), v[1].as_str().unwrap_or(""))).small().color(theme::DIM)); }
    }); });
}

fn graph(l: &Value, ui: &mut egui::Ui) {
    let r = ui.available_rect_before_wrap().shrink(14.0);
    let states: Vec<&str> = l["states"].as_array().into_iter().flatten().filter_map(|s| s.as_str()).collect();
    let p = ui.painter();
    if states.is_empty() { p.text(r.center(), egui::Align2::CENTER_CENTER, "This one has no states. Its values are on the right.", egui::FontId::proportional(13.0), theme::DIM); return; }
    let n = states.len() as f32;
    let half = vec2(52.0, 15.0);
    let at = |i: usize| { let a = i as f32 / n * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2; r.center() + vec2(a.cos() * (r.width() * 0.5 - half.x).max(0.0), a.sin() * (r.height() * 0.5 - half.y).max(0.0)) };
    let find = |s: &str| states.iter().position(|x| *x == s);
    let last = l["log"].as_array().and_then(|l| l.last());
    let fresh = last.and_then(|h| h["ago"].as_f64()).unwrap_or(9.0) < 1.5;
    let mouse = ui.ctx().pointer_hover_pos();
    let mut hint = None;
    for x in l["rules"].as_array().into_iter().flatten() {
        let Some(to) = find(text(x, "to")) else { continue };
        let from: Vec<usize> = match text(x, "from") { "*" | "any" => (0..states.len()).filter(|i| *i != to).collect(), f => f.split(',').filter_map(find).collect() };
        for f in from {
            let (a, b) = (at(f), at(to));
            let d = (b - a).normalized();
            // Beside the straight line, so that there and back do not cover each other.
            let side = vec2(-d.y, d.x) * 7.0;
            let edge = |c: egui::Pos2, d: egui::Vec2| c + d * (half.x / d.x.abs().max(1e-3)).min(half.y / d.y.abs().max(1e-3)).min((b - a).length() * 0.5);
            let (a, b) = (edge(a, d) + side, edge(b, -d) + side);
            let now = fresh && last.is_some_and(|h| text(h, "from") == states[f] && text(h, "to") == states[to]);
            let near = mouse.is_some_and(|m| { let t = ((m - a).dot(b - a) / (b - a).length_sq().max(1.0)).clamp(0.0, 1.0); (a + (b - a) * t).distance(m) < 6.0 });
            if near { hint = Some(text(x, "why").to_string()); }
            let c = if now { theme::ACCENT } else if near { Color32::WHITE } else { Color32::from_white_alpha(70) };
            let w = egui::Stroke::new(if now { 2.5 } else { 1.3 }, c);
            p.line_segment([a, b], w);
            for s in [0.45f32, -0.45] { let v = -d * 8.0; p.line_segment([b, b + vec2(v.x * s.cos() - v.y * s.sin(), v.x * s.sin() + v.y * s.cos())], w); }
        }
    }
    for (i, s) in states.iter().enumerate() {
        let on = *s == text(l, "state");
        let b = egui::Rect::from_center_size(at(i), half * 2.0);
        p.rect(b, 6.0, if on { theme::ACCENT.gamma_multiply(0.35) } else { theme::PANEL }, egui::Stroke::new(if on { 2.0 } else { 1.0 }, if on { theme::ACCENT } else { Color32::from_white_alpha(60) }), egui::StrokeKind::Inside);
        p.text(b.center(), egui::Align2::CENTER_CENTER, s, egui::FontId::proportional(13.0), if on { Color32::WHITE } else { theme::TEXT });
    }
    if let (Some(t), Some(m)) = (hint.filter(|t| !t.is_empty()), mouse) {
        let g = p.layout_no_wrap(format!("when: {t}"), egui::FontId::proportional(12.5), Color32::WHITE);
        let q = pos2((m.x + 12.0).min(r.right() - g.size().x), m.y - 22.0);
        p.rect_filled(egui::Rect::from_min_size(q, g.size()).expand(4.0), 4.0, Color32::from_black_alpha(220));
        p.galley(q, g, Color32::WHITE);
    }
}
