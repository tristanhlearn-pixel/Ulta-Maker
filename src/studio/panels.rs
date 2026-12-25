//! The editing page: bar on top, objects on the left, their values on the right, assets, console and
//! assistant below, and the scene or an open file in the middle.
use super::{Act, Bottom, Studio, assets, edits, hub, link, modeler, theme};
use crate::script::{Owned, world_api::ModelRef};
use bevy::gizmos::transform_gizmo::{TransformGizmoMode, TransformGizmoSettings, TransformGizmoSpace};
use bevy::prelude::*;
use bevy_egui::egui::{self, Color32, RichText, vec2};
use serde_json::{Value, json};

pub fn ui(world: &mut World, s: &mut Studio, full: &mut egui::Ui, acts: &mut Vec<Act>) {
    if !s.show_ui {
        s.view = full.ctx().content_rect();
        scene(s, full);
        return;
    }
    if s.modeler.is_some() { return shaping(s, full, acts); }
    bar(world, s, full, acts);
    // While the game runs, only the bar and the bottom panel are in the way.
    let editing = !s.playing || s.fly;
    egui::Panel::bottom("bottom").default_size(238.0).size_range(120.0..=600.0).resizable(true).show(full, |ui| fixed(ui, |ui| bottom(s, ui, acts, &link_context(world, s))));
    if editing {
        egui::Panel::left("tree").default_size(210.0).size_range(140.0..=420.0).resizable(true).show(full, |ui| fixed(ui, |ui| tree(world, s, ui, acts)));
        // An open file has a preview there instead.
        if s.tab == 0 { egui::Panel::right("props").default_size(290.0).size_range(220.0..=480.0).resizable(true).show(full, |ui| {
            fixed(ui, |ui| { egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                if s.selected.is_some() { inspector(world, s, ui, acts); } else { scenery(s, ui, acts); }
            }); });
        }); }
    }
    let frame = egui::Frame::NONE.fill(theme::BG);
    egui::CentralPanel::default().frame(frame).show(full, |ui| {
        if !s.tabs.is_empty() { tabs(s, ui); }
        if s.tab > 0 { ui.add_space(2.0); assets::editor(s, ui, acts); s.view = egui::Rect::NOTHING; return; }
        s.view = ui.available_rect_before_wrap();
        let r = ui.interact(s.view, egui::Id::new("scene view"), egui::Sense::hover());
        scene(s, ui);
        if let (Some(d), Some(p)) = (r.dnd_release_payload::<assets::Drag>(), ui.ctx().pointer_interact_pos()) { acts.push(Act::Drop(d.0.clone(), Some((p.x - s.view.min.x, p.y - s.view.min.y)))); }
        if egui::DragAndDrop::has_payload_of_type::<assets::Drag>(ui.ctx()) && r.contains_pointer() { ui.painter().rect_stroke(s.view.shrink(1.0), 0.0, egui::Stroke::new(2.0, theme::ACCENT), egui::StrokeKind::Inside); }
        let hint = if s.playing && !s.fly { "F6 pauses and frees the mouse     F5 stops" } else { "Right mouse + WASD to fly     Middle mouse slides     Alt + drag orbits     F frames the selection" };
        ui.painter().text(s.view.left_bottom() + vec2(10.0, -10.0), egui::Align2::LEFT_BOTTOM, hint, egui::FontId::proportional(11.5), Color32::from_white_alpha(120));
        ui.painter().text(s.view.right_top() + vec2(-10.0, 8.0), egui::Align2::RIGHT_TOP, format!("{:.0} fps", 1000.0 / s.frame_ms.max(0.01)), egui::FontId::proportional(11.5), Color32::from_white_alpha(120));
    });
}

/// The modelling view: steps on the left, tools on the right.
fn shaping(s: &mut Studio, full: &mut egui::Ui, acts: &mut Vec<Act>) {
    egui::Panel::top("shape bar").exact_size(42.0).show(full, |ui| { ui.horizontal_centered(|ui| modeler::bar(s, ui, acts)); });
    egui::Panel::left("shape steps").default_size(230.0).size_range(170.0..=420.0).resizable(true).show(full, |ui| fixed(ui, |ui| modeler::left(s, ui)));
    egui::Panel::right("shape tools").default_size(270.0).size_range(220.0..=420.0).resizable(true).show(full, |ui| fixed(ui, |ui| modeler::right(s, ui)));
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::BG)).show(full, |ui| {
        s.view = ui.available_rect_before_wrap();
        scene(s, ui);
        ui.painter().text(s.view.left_bottom() + vec2(10.0, -10.0), egui::Align2::LEFT_BOTTOM, modeler::hint(s), egui::FontId::proportional(13.0), Color32::from_white_alpha(210));
    });
}

/// Gives contents exactly the room there is. Otherwise a panel grows with whatever is a little too wide.
fn fixed(ui: &mut egui::Ui, f: impl FnOnce(&mut egui::Ui)) {
    let r = ui.available_rect_before_wrap();
    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r));
    c.set_clip_rect(ui.clip_rect().intersect(r.expand2(vec2(4.0, 0.0))));
    f(&mut c);
    ui.advance_cursor_after_rect(r);
}

fn scene(s: &Studio, ui: &egui::Ui) {
    ui.painter().rect_filled(s.view, 0.0, Color32::BLACK);
    if let Some((_, _, id)) = &s.picture { ui.painter().image(*id, s.view, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE); }
}

/// What the assistant is told about the window. Drawn panels hold the studio, so this reads from it.
fn link_context(world: &World, s: &Studio) -> String {
    link::describe(world, s)
}

fn bar(world: &mut World, s: &mut Studio, full: &mut egui::Ui, acts: &mut Vec<Act>) {
    egui::Panel::top("bar").exact_size(42.0).show(full, |ui| {
        ui.horizontal_centered(|ui| {
            let leave = |s: &mut Studio, a: Act, acts: &mut Vec<Act>| if s.unsaved() { s.leave = Some(a); } else { acts.push(a); };
            if ui.button("Games").on_hover_text("Back to all games").clicked() { leave(s, Act::Hub, acts); }
            let title = s.games.iter().find(|c| Some(&c.name) == s.game.as_ref()).map_or(String::new(), |c| c.title.clone());
            ui.label(RichText::new(title).strong().color(Color32::WHITE));
            egui::ComboBox::from_id_salt("scene").selected_text(s.scene.clone().unwrap_or("no scene".into())).show_ui(ui, |ui| for n in s.scenes.clone() { if ui.selectable_label(s.scene.as_ref() == Some(&n), &n).clicked() && s.scene.as_ref() != Some(&n) { leave(s, Act::Scene(n), acts); } });
            ui.separator();
            if s.playing {
                if ui.add(egui::Button::new(RichText::new("Stop").color(theme::BAD))).on_hover_text("F5").clicked() { acts.push(Act::Stop); }
                if s.fly { if ui.button("Continue").clicked() { acts.push(Act::Continue); } } else if ui.button("Pause").on_hover_text("F6").clicked() { acts.push(Act::Pause); }
            } else if theme::primary(ui, "Play", true) { acts.push(Act::Play); }
            ui.separator();
            let mut g = world.resource_mut::<TransformGizmoSettings>();
            for (m, t, k) in [(TransformGizmoMode::Translate, "Move", "W"), (TransformGizmoMode::Rotate, "Rotate", "E"), (TransformGizmoMode::Scale, "Scale", "R")] { if ui.selectable_label(g.mode == m, t).on_hover_text(k).clicked() { g.mode = m; } }
            let local = g.space == TransformGizmoSpace::Local;
            if ui.selectable_label(local, "Own axes").on_hover_text("Move along the object's own directions (X)").clicked() { g.space = if local { TransformGizmoSpace::World } else { TransformGizmoSpace::Local }; }
            ui.separator();
            if ui.add_enabled(!s.undo.is_empty(), egui::Button::new("Undo")).on_hover_text("Ctrl+Z").clicked() { acts.push(Act::Undo); }
            if ui.add_enabled(!s.redo.is_empty(), egui::Button::new("Redo")).on_hover_text("Ctrl+Shift+Z").clicked() { acts.push(Act::Redo); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Export").clicked() { if s.unsaved() { acts.push(Act::Save); } let g = s.game.clone().unwrap_or_default(); hub::start_export(s, &g); }
                if ui.add_enabled(s.unsaved(), egui::Button::new(if s.unsaved() { "Save *" } else { "Saved" })).on_hover_text("Ctrl+S").clicked() { acts.push(Act::Save); }
            });
        });
    });
}

fn tabs(s: &mut Studio, ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, theme::PANEL);
    let mut close = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(6.0, 3.0))), |ui| {
        egui::ScrollArea::horizontal().auto_shrink(false).show(ui, |ui| ui.horizontal(|ui| {
            if ui.selectable_label(s.tab == 0, "Scene").clicked() { s.tab = 0; }
            for (i, t) in s.tabs.iter().enumerate() {
                if ui.selectable_label(s.tab == i + 1, format!("{}{}", t.id, if t.dirty() { " *" } else { "" })).clicked() { s.tab = i + 1; }
                if ui.add(egui::Button::new(RichText::new("x").small()).frame(false)).on_hover_text("Close").clicked() { close = Some(i); }
            }
        }));
    });
    if let Some(i) = close {
        if s.tabs[i].dirty() { s.tab = i + 1; s.toast("Save this file first, or undo its changes", false); return; }
        s.tabs.remove(i);
        if s.tab > i { s.tab -= 1; }
    }
}

fn name(world: &World, e: Entity) -> String {
    world.get::<Name>(e).map_or("unnamed".into(), |n| n.to_string())
}

fn tree(world: &mut World, s: &mut Studio, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut s.filter).hint_text("Find an object").desired_width(ui.available_width() - 66.0));
        ui.menu_button("+ Add", |ui| {
            for (n, m) in [("Box", "geo.box(1, 1, 1, { bevel = 0.02 })"), ("Ball", "geo.sphere(0.5)"), ("Cylinder", "geo.cylinder(0.5, 1)"), ("Floor", "geo.plane(10, 10)")] {
                if ui.button(n).clicked() { acts.push(Act::Shape(n.to_lowercase(), m)); ui.close(); }
            }
            if ui.button("Shape by hand...").on_hover_text("A new model you form yourself, face by face").clicked() { acts.push(Act::NewShape); ui.close(); }
            ui.separator();
            if ui.button("Lamp").clicked() { acts.push(Act::AddHere(json!({"name": "lamp", "light": {"type": "point", "intensity": 10, "range": 12, "color": "#ffdcae"}}))); ui.close(); }
            if ui.button("Spotlight").clicked() { acts.push(Act::AddHere(json!({"name": "spotlight", "rot": {"vec3": [-60, 0, 0]}, "light": {"type": "spot", "intensity": 30, "range": 20, "angle": 40}}))); ui.close(); }
            ui.separator();
            ui.label(RichText::new("Or drag anything in\nfrom the assets below").color(theme::DIM).small());
        });
    });
    let find = s.filter.to_lowercase();
    let mut roots: Vec<(String, Entity)> = world.query_filtered::<(Entity, Option<&Name>), (With<Owned>, Without<ChildOf>)>().iter(world).map(|(e, n)| (s.names.get(&e).cloned().unwrap_or_else(|| n.map_or("unnamed".into(), |n| n.to_string())), e)).filter(|r| find.is_empty() || r.0.to_lowercase().contains(&find)).collect();
    // By number within a name, so crate 2 does not follow crate 10.
    let split = |n: &str| match n.rsplit_once(' ') { Some((a, b)) if b.parse::<u32>().is_ok() => (a.to_lowercase(), b.parse::<u32>().unwrap()), _ => (n.to_lowercase(), 0) };
    roots.sort_by_cached_key(|r| (split(&r.0), r.1.index()));
    ui.label(RichText::new(format!("{} objects", roots.len())).color(theme::DIM).small());
    egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, 21.0, roots.len(), |ui, r| for (n, e) in &roots[r] {
        let hidden = world.get::<Visibility>(*e) == Some(&Visibility::Hidden);
        let has = |b: bool, t: &'static str| if b { t } else { "" };
        let kind = [has(world.get::<PointLight>(*e).is_some() || world.get::<SpotLight>(*e).is_some(), "light"), has(world.get::<ModelRef>(*e).is_some(), "")].concat();
        let mut t = RichText::new(n);
        if hidden { t = t.color(theme::DIM); }
        let b = ui.add(egui::Button::selectable(s.selected == Some(*e), t).min_size(vec2(ui.available_width(), 21.0)).right_text(RichText::new(kind).small().color(theme::DIM)));
        if b.clicked() { acts.push(Act::Select(Some(*e))); }
        if b.double_clicked() { acts.push(Act::Focus); }
    });
}

/// The name of a value, in a column of its own.
fn tag(ui: &mut egui::Ui, w: f32, text: &str) {
    let (r, resp) = ui.allocate_exact_size(vec2(w, 21.0), egui::Sense::hover());
    let g = ui.painter().layout_job(egui::text::LayoutJob { wrap: egui::text::TextWrapping::truncate_at_width(w), ..egui::text::LayoutJob::simple_singleline(text.into(), egui::FontId::proportional(13.0), theme::DIM) });
    if g.elided { resp.on_hover_text(text); }
    ui.painter().galley(egui::pos2(r.min.x, r.center().y - g.size().y * 0.5), g, theme::DIM);
}

/// Three numbers side by side, tinted like the axes they move along.
fn row(ui: &mut egui::Ui, label: &str, v: &mut Vec3, speed: f64) -> bool {
    ui.horizontal(|ui| {
        tag(ui, 58.0, label);
        let w = ((ui.available_width() - 2.0 * ui.spacing().item_spacing.x) / 3.0).floor();
        // Showing a value rounds it, so only real edits count.
        let keep = *v;
        let mut hit = false;
        for (k, c) in [Color32::from_rgb(226, 98, 90), Color32::from_rgb(122, 190, 98), Color32::from_rgb(92, 146, 232)].into_iter().enumerate() {
            let r = ui.add_sized([w, 21.0], egui::DragValue::new(&mut v[k]).speed(speed).max_decimals(3));
            ui.painter().vline(r.rect.left() + 1.0, r.rect.y_range().shrink(3.0), egui::Stroke::new(2.0, c));
            hit |= r.changed();
        }
        if !hit { *v = keep; }
        hit
    }).inner
}

/// One value of a script, model or light: `[name, type, value]`. Returns the new value when changed.
fn field(ui: &mut egui::Ui, f: &Value) -> Option<Value> {
    let label = f[0].as_str().unwrap_or("");
    ui.horizontal(|ui| {
        tag(ui, 98.0, label);
        match f[1].as_str() {
            Some("number") if f[3][1].is_number() => {
                let mut v = f[2].as_f64().unwrap_or(0.0);
                ui.spacing_mut().slider_width = (ui.available_width() - 64.0).max(50.0);
                let r = ui.add(egui::Slider::new(&mut v, f[3][0].as_f64().unwrap_or(0.0)..=f[3][1].as_f64().unwrap_or(1.0)).max_decimals(3));
                (r.changed() && (r.dragged() || r.has_focus() || r.clicked() || r.drag_stopped())).then(|| json!(v))
            }
            Some("string") if f[3][0].is_string() => {
                let now = f[2].as_str().unwrap_or("").to_string();
                let mut to = None;
                egui::ComboBox::from_id_salt(label).width(ui.available_width() - 8.0).selected_text(&now).show_ui(ui, |ui| for c in f[3].as_array().into_iter().flatten().filter_map(|c| c.as_str()) { if ui.selectable_label(c == now, c).clicked() { to = Some(json!(c)); } });
                to
            }
            Some("number") => { let mut v = f[2].as_f64().unwrap_or(0.0); let speed = (v.abs() * 0.01).max(0.005); ui.add(egui::DragValue::new(&mut v).speed(speed).max_decimals(3)).changed().then(|| json!(v)) }
            Some("boolean") => { let mut v = f[2].as_bool().unwrap_or(false); ui.checkbox(&mut v, "").changed().then(|| json!(v)) }
            Some("string") => {
                let mut t = f[2].as_str().unwrap_or("").to_string();
                // Colours get a picker; every other text gets a line that applies on Enter.
                if t.len() == 7 && t.starts_with('#') && let Ok(c) = Color32::from_hex(&t) {
                    let mut rgb = [c.r(), c.g(), c.b()];
                    return ui.color_edit_button_srgb(&mut rgb).changed().then(|| json!(format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])));
                }
                let r = ui.add(egui::TextEdit::singleline(&mut t).desired_width(ui.available_width()));
                r.changed().then(|| json!(t))
            }
            Some("vector") => {
                let mut v = Vec3::from_array(std::array::from_fn(|i| f[2][i].as_f64().unwrap_or(0.0) as f32));
                let mut hit = false;
                for k in 0..3 { hit |= ui.add(egui::DragValue::new(&mut v[k]).speed(0.02).max_decimals(2)).changed(); }
                hit.then(|| edits::vec3(v))
            }
            _ => None,
        }
    }).inner
}

fn inspector(world: &mut World, s: &mut Studio, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
    let Some((e, t)) = s.selected.and_then(|e| Some((e, *world.get::<Transform>(e)?))) else { return };
    let about = s.about.clone();
    let txt = |k: &str| about[k].as_str().unwrap_or("").to_string();
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.heading(name(world, e));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| if ui.button("x").on_hover_text("Deselect (Esc)").clicked() { acts.push(Act::Select(None)); });
    });
    let from = txt("prefab");
    if txt("key").is_empty() { ui.label(RichText::new("Made by a script while running, so changes here are not kept.").color(theme::WARN).small()); }
    else if !from.is_empty() { ui.label(RichText::new(format!("from {from}")).color(theme::DIM).small()); }
    ui.horizontal_wrapped(|ui| {
        if ui.button("Frame").on_hover_text("F").clicked() { acts.push(Act::Focus); }
        if ui.button("Duplicate").on_hover_text("Ctrl+D").clicked() { acts.push(Act::Duplicate); }
        if ui.button("Delete").on_hover_text("Delete").clicked() { acts.push(Act::Remove); }
        if ui.button("Drop").on_hover_text("Put it down on whatever is below").clicked() { acts.push(Act::Ground); }
        if s.playing && ui.button("Keep").on_hover_text("Keep it where the game has moved it (K)").clicked() { acts.push(Act::KeepPlace); }
    });
    let mine = s.edits.about(&txt("key"));
    if !mine.is_empty() && !s.playing {
        ui.label(RichText::new(format!("Changed by hand: {}", mine.join(", "))).color(theme::DIM).small());
        ui.horizontal(|ui| {
            if ui.small_button("Undo these").on_hover_text("Back to what the scene's file says").clicked() { acts.push(Act::Reset); }
            if !from.is_empty() && s.assets.items.iter().any(|i| i.kind == "prefabs" && i.name == from) && mine.iter().any(|m| !["pos", "rot", "name"].contains(&m.as_str())) && ui.small_button(format!("Give to every {from}")).on_hover_text("All of them change, in every scene. Its place stays its own.").clicked() { acts.push(Act::Master); }
        });
    }
    theme::title(ui, "Place");
    let mut n = t;
    row(ui, "Position", &mut n.translation, 0.02);
    let (y, x, z) = t.rotation.to_euler(EulerRot::YXZ);
    // Adding zero turns -0 into 0.
    let mut r = vec3(x.to_degrees(), y.to_degrees(), z.to_degrees()) + 0.0;
    if row(ui, "Rotation", &mut r, 0.5) { n.rotation = Quat::from_euler(EulerRot::YXZ, r.y.to_radians(), r.x.to_radians(), r.z.to_radians()); }
    row(ui, "Scale", &mut n.scale, 0.01);
    if n != t { acts.push(Act::Move(e, n)); }

    if let Some(m) = world.get::<ModelRef>(e) {
        theme::title(ui, "Model");
        // Models built with their own params carry them after a question mark.
        let (id, tris) = (m.id.split('?').next().unwrap_or("").to_string(), m.model.geo.tri_count());
        ui.horizontal(|ui| {
            ui.label(if id.is_empty() || id.starts_with("inline") { "made in the scene".to_string() } else { id.clone() });
            ui.label(RichText::new(format!("{tris} triangles")).color(theme::DIM).small());
            if s.assets.items.iter().any(|i| i.kind == "models" && i.name == id) && ui.small_button("Edit").clicked() { acts.push(Act::OpenModel(id.clone())); }
        });
        for f in about["params"].as_array().into_iter().flatten() {
            if let Some(v) = field(ui, f) { let k = f[0].as_str().unwrap_or(""); acts.push(Act::Field(format!("params.{k}"), v.clone(), format!("e:model({}, {{ [{}] = {} }})", edits::quote(&id), edits::quote(k), edits::luau(&v)))); }
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Material").color(theme::DIM));
            let now = txt("material");
            egui::ComboBox::from_id_salt("material").width(150.0).selected_text(if now.is_empty() { "from the model".into() } else { now.clone() }).show_ui(ui, |ui| {
                let list: Vec<String> = s.assets.items.iter().filter(|i| i.kind == "materials").map(|i| i.name.clone()).collect();
                for m in list { if ui.selectable_label(now == m, &m).clicked() { acts.push(assets::material(&m)); } }
            });
            if s.assets.items.iter().any(|i| i.kind == "materials" && i.name == now) && ui.small_button("Edit").clicked() { acts.push(Act::Edit(format!("materials/{now}"))); }
        });
    }
    if let Some(l) = about["light"].as_array() {
        theme::title(ui, "Light");
        for f in l { if let Some(v) = field(ui, f) { let k = f[0].as_str().unwrap_or(""); acts.push(Act::Field(format!("light.{k}"), v.clone(), format!("local d = table.clone(rawget(e, \"_from\").def.light) d[{}] = {} rawget(e, \"_from\").def.light = d e:light(d)", edits::quote(k), edits::luau(&v)))); } }
    }
    for sc in about["scripts"].as_array().into_iter().flatten() {
        let n = sc["name"].as_str().unwrap_or("script");
        ui.horizontal(|ui| {
            theme::title(ui, n);
            if n != "inline" && ui.small_button("Edit").clicked() { acts.push(Act::Edit(format!("scripts/{n}"))); }
        });
        for f in sc["values"].as_array().into_iter().flatten() {
            if let Some(v) = field(ui, f) { acts.push(Act::Value(sc["index"].as_u64().unwrap_or(0), f[0].as_str().unwrap_or("").into(), v)); }
        }
    }
    if let Some(b) = world.get::<avian3d::prelude::RigidBody>(e) { theme::title(ui, "Body"); ui.label(format!("{b:?}").to_lowercase()); }
    let tags: Vec<&str> = about["tags"].as_array().into_iter().flatten().filter_map(|t| t.as_str()).collect();
    if !tags.is_empty() { theme::title(ui, "Tags"); ui.label(tags.join(", ")); }
}

fn scenery(s: &mut Studio, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
    ui.add_space(4.0);
    ui.heading("Scene");
    ui.label(RichText::new("Click something to change it. These settings are the light, air and lens of the whole scene.").color(theme::DIM).small());
    let sets = [("Sun and sky", 0..7), ("Lens", 7..14)];
    for (t, r) in sets {
        theme::title(ui, t);
        for (k, label, v, lo, hi) in &mut s.env[r] {
            ui.horizontal(|ui| {
                tag(ui, 92.0, label);
                ui.spacing_mut().slider_width = (ui.available_width() - 70.0).max(50.0);
                // Showing a value rounds it, so only a person moving it counts.
                let mut x = *v;
                let r = ui.add(egui::Slider::new(&mut x, *lo..=*hi).max_decimals(3));
                if r.changed() && (r.dragged() || r.has_focus() || r.clicked() || r.drag_stopped()) { *v = x; acts.push(Act::Env(k, x)); }
            });
        }
    }
    ui.add_space(8.0);
    if let Some(n) = s.scene.clone() && ui.button("Open the scene's file").clicked() { acts.push(Act::Edit(format!("scenes/{n}"))); }
}

fn bottom(s: &mut Studio, ui: &mut egui::Ui, acts: &mut Vec<Act>, context: &str) {
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        let con = if s.unread > 0 { format!("Console ({})", s.unread) } else { "Console".into() };
        for (b, t) in [(Bottom::Assets, "Assets".to_string()), (Bottom::Console, con), (Bottom::Logic, "Logic".to_string()), (Bottom::Assistant, if s.assistant.busy() { "Assistant, working".into() } else { "Assistant".to_string() })] {
            let t = if b == Bottom::Console && s.unread > 0 { RichText::new(t).color(theme::BAD) } else { RichText::new(t) };
            if ui.selectable_label(s.bottom == b, t).clicked() { s.bottom = b; }
        }
        if s.bottom == Bottom::Console { s.unread = 0; }
    });
    ui.separator();
    match s.bottom {
        Bottom::Assets => assets::browser(s, ui, acts),
        Bottom::Assistant => { let root = s.root.clone(); s.assistant.ui(ui, &root, context); }
        Bottom::Console => console(s, ui, acts),
        Bottom::Logic => super::logic::ui(s, ui, acts),
    }
}

fn console(s: &mut Studio, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
    let h = ui.available_height() - 30.0;
    egui::ScrollArea::vertical().id_salt("log").max_height(h).stick_to_bottom(true).auto_shrink(false).show(ui, |ui| for (l, t) in &s.log {
        let c = match *l { "error" => theme::BAD, "warn" => theme::WARN, "in" => theme::DIM, _ => theme::TEXT };
        ui.add(egui::Label::new(RichText::new(t).monospace().color(c)).wrap());
    });
    ui.horizontal(|ui| {
        let r = ui.add(egui::TextEdit::singleline(&mut s.code).hint_text("Run Luau, such as world.find(\"player\").pos").desired_width(ui.available_width() - 64.0).font(egui::TextStyle::Monospace));
        if ui.button("Clear").clicked() { s.log.clear(); }
        if r.has_focus() {
            let (up, down) = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown)));
            if up && s.back < s.history.len() { s.back += 1; s.code = s.history[s.history.len() - s.back].clone(); }
            if down && s.back > 0 { s.back -= 1; s.code = if s.back == 0 { String::new() } else { s.history[s.history.len() - s.back].clone() }; }
        }
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !s.code.trim().is_empty() {
            let c = std::mem::take(&mut s.code);
            s.back = 0;
            s.history.push(c.clone());
            s.log.push(("in", format!("> {c}")));
            acts.push(Act::Exec(c));
            r.request_focus();
        }
    });
}
