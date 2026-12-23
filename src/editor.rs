//! The editor window: the running game with a scene tree, inspector, environment sliders, console and
//! move/rotate/scale handles. Changes made by hand are recorded as Luau lines, and a local link lets an
//! AI agent work in this same window and see what is selected.
use crate::script::{self, Owned, Running};
use bevy::camera_controller::free_camera::{FreeCamera, FreeCameraPlugin, FreeCameraState};
use bevy::gizmos::transform_gizmo::{TransformGizmoCamera, TransformGizmoFocus, TransformGizmoMode, TransformGizmoPlugin, TransformGizmoSettings};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use bevy_egui::{EguiContexts, EguiPlugin, EguiGlobalSettings, EguiPrimaryContextPass, PrimaryEguiContext, egui};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};

#[derive(Resource)]
pub struct Editor {
    game: String,
    scene: Option<String>,
    root: PathBuf,
    open: bool,
    fly: bool,
    selected: Option<Entity>,
    before: Option<Transform>,
    filter: String,
    code: String,
    history: Vec<String>,
    log: Vec<(&'static str, String)>,
    edits: Vec<String>,
    env: Vec<(&'static str, f32, f32, f32)>,
    newest: Option<SystemTime>,
    checked: Instant,
    scenes: Vec<String>,
    frame_ms: f32,
}

/// The render layer Bevy puts the handles on.
const HANDLES: usize = 15;

/// A request from an agent, and where to send the answer.
type Job = (String, Value, mpsc::Sender<Value>);
struct Link(mpsc::Receiver<Job>);

/// The panels turn into a list of things to do, applied with full access to the world afterwards.
enum Act {
    Exec(String),
    Reload(Option<String>),
    Select(Option<Entity>),
    Move(Entity, Transform),
}

pub fn install(app: &mut App, root: &Path, game: &str, scene: Option<String>) {
    let (tx, rx) = mpsc::channel();
    if let Err(e) = listen(root, game, tx) {
        eprintln!("agents cannot connect to this window: {e}");
    }
    let env = vec![("sunElevation", 45.0, -10.0, 90.0), ("sunAzimuth", 35.0, 0.0, 360.0), ("sun", 1.0, 0.0, 3.0), ("ambient", 0.8, 0.0, 3.0), ("exposure", 0.0, -4.0, 5.0), ("fog", 0.0, 0.0, 0.1), ("clouds", 0.4, 0.0, 1.0), ("bloom", 0.12, 0.0, 1.0), ("contrast", 1.12, 0.5, 2.0), ("saturation", 1.08, 0.0, 2.0), ("temperature", 0.0, -1.0, 1.0)];
    app.insert_resource(Editor { game: game.into(), scene, root: root.into(), open: true, fly: true, selected: None, before: None, filter: String::new(), code: String::new(), history: vec![], log: vec![], edits: vec![], env, newest: crate::agent::newest_file(root, game), checked: Instant::now(), scenes: crate::agent::scenes(root, game), frame_ms: 16.0 });
    app.insert_non_send(Link(rx));
    app.add_plugins((EguiPlugin::default(), TransformGizmoPlugin, FreeCameraPlugin));
    app.add_systems(Startup, |mut run: ResMut<Running>, cam: Query<Entity, With<crate::env::MainCamera>>, mut c: Commands, mut egui: ResMut<EguiGlobalSettings>| {
        run.0 = false;
        egui.auto_create_primary_context = false;
        for e in &cam { c.entity(e).insert((TransformGizmoCamera, FreeCamera::default(), PrimaryEguiContext)); }
    });
    app.add_systems(EguiPrimaryContextPass, panels);
    app.add_systems(Update, (keys, pick, serve_link, hot_reload, record));
    app.add_systems(Last, match_overlay);
}

fn panels(world: &mut World, params: &mut bevy::ecs::system::SystemState<EguiContexts>) {
    let ctx = {
        let Ok(mut c) = params.get_mut(world) else { return };
        let Ok(c) = c.ctx_mut() else { return };
        c.clone()
    };
    let lines: Vec<_> = crate::logs::drain().into_iter().map(|l| (l.level, l.text)).collect();
    for (l, t) in &lines { if *l != "print" { eprintln!("{l} {t}"); } }
    let mut acts = Vec::new();
    let dt = world.resource::<Time<Real>>().delta_secs();
    let running = world.resource::<Running>().0;
    let mut run = running;
    world.resource_scope(|world, mut ed: Mut<Editor>| {
        ed.frame_ms += (dt * 1000.0 - ed.frame_ms) * 0.05;
        ed.log.extend(lines);
        let extra = ed.log.len().saturating_sub(400);
        ed.log.drain(..extra);
        if !ed.open { return; }
        let ed = &mut *ed;
        let mut full = egui::Ui::new(ctx.clone(), egui::Id::new("editor"), egui::UiBuilder::new().layer_id(egui::LayerId::background()).max_rect(ctx.content_rect()));
        egui::Panel::top("bar").show(&mut full, |ui| {
            ui.horizontal(|ui| {
                ui.strong(&ed.game);
                let now = ed.scene.clone().unwrap_or("start scene".into());
                egui::ComboBox::from_id_salt("scene").selected_text(now).show_ui(ui, |ui| for s in ed.scenes.clone() { if ui.selectable_label(ed.scene.as_deref() == Some(&s), &s).clicked() { acts.push(Act::Reload(Some(s))); } });
                ui.separator();
                if ui.button(if running { "Pause (F5)" } else { "Play (F5)" }).clicked() { run = !running; }
                if ui.button("Restart (F6)").clicked() { acts.push(Act::Reload(ed.scene.clone())); }
                ui.checkbox(&mut ed.fly, "Fly camera (F2)");
                ui.separator();
                let mut g = world.resource_mut::<TransformGizmoSettings>();
                for (m, t) in [(TransformGizmoMode::Translate, "Move"), (TransformGizmoMode::Rotate, "Rotate"), (TransformGizmoMode::Scale, "Scale")] { if ui.selectable_label(g.mode == m, t).clicked() { g.mode = m; } }
                ui.separator();
                ui.label(format!("{:.1} ms  ({:.0} fps)", ed.frame_ms, 1000.0 / ed.frame_ms.max(0.01)));
                ui.weak("F1 hides the panels");
            });
        });
        egui::Panel::left("tree").default_size(220.0).show(&mut full, |ui| {
            ui.add(egui::TextEdit::singleline(&mut ed.filter).hint_text("Find..."));
            let mut roots: Vec<(String, Entity)> = world.query_filtered::<(Entity, Option<&Name>), (With<Owned>, Without<ChildOf>)>().iter(world).map(|(e, n)| (n.map_or("unnamed".into(), |n| n.to_string()), e)).filter(|r| r.0.to_lowercase().contains(&ed.filter.to_lowercase())).collect();
            roots.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
            ui.weak(format!("{} objects", roots.len()));
            egui::ScrollArea::vertical().auto_shrink(false).show_rows(ui, 18.0, roots.len(), |ui, r| for (n, e) in &roots[r] { if ui.selectable_label(ed.selected == Some(*e), n).clicked() { acts.push(Act::Select(Some(*e))); } });
        });
        egui::Panel::right("props").default_size(270.0).show(&mut full, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                if let Some((e, t)) = ed.selected.and_then(|e| Some((e, *world.get::<Transform>(e)?))) {
                    ui.heading(world.get::<Name>(e).map_or("unnamed".into(), |n| n.to_string()));
                    ui.weak(format!("#{}", e.to_bits()));
                    let mut n = t;
                    // Showing a value rounds it, so only real edits count.
                    let row = |ui: &mut egui::Ui, l: &str, v: &mut Vec3, s: f32| ui.horizontal(|ui| { ui.label(l); let keep = *v; let mut hit = false; for k in 0..3 { hit |= ui.add(egui::DragValue::new(&mut v[k]).speed(s).max_decimals(3)).changed(); } if !hit { *v = keep; } }).inner;
                    row(ui, "position", &mut n.translation, 0.02);
                    let (y, x, z) = t.rotation.to_euler(EulerRot::YXZ);
                    let old = vec3(x.to_degrees(), y.to_degrees(), z.to_degrees());
                    let mut r = old;
                    row(ui, "rotation", &mut r, 0.5);
                    if r != old { n.rotation = Quat::from_euler(EulerRot::YXZ, r.y.to_radians(), r.x.to_radians(), r.z.to_radians()); }
                    row(ui, "scale", &mut n.scale, 0.01);
                    if n != t { acts.push(Act::Move(e, n)); }
                    if let Some(m) = world.get::<script::world_api::ModelRef>(e) { ui.label(format!("model: {}", m.id)); ui.label(format!("{} triangles", m.model.geo.tri_count())); }
                    if let Some(b) = world.get::<avian3d::prelude::RigidBody>(e) { ui.label(format!("body: {b:?}")); }
                    let id = e.to_bits();
                    ui.horizontal(|ui| {
                        if ui.button("Focus").clicked() { acts.push(Act::Exec(format!("local e = world.byId({id}) world.camera.pos = e.worldPos + vec3(3, 2, 4) world.camera:lookAt(e.worldPos)"))); }
                        if ui.button("Delete").clicked() { acts.push(Act::Exec(format!("world.byId({id}):destroy()"))); ed.edits.push(format!("-- removed {}", world.get::<Name>(e).map_or("unnamed".into(), |n| n.to_string()))); acts.push(Act::Select(None)); }
                    });
                } else {
                    ui.weak("Click something in the scene to select it.");
                }
                ui.separator();
                ui.collapsing("Environment", |ui| {
                    for (k, v, lo, hi) in &mut ed.env {
                        let step = (*hi - *lo) as f64 / 1000.0;
                        if ui.add(egui::Slider::new(v, *lo..=*hi).step_by(step).text(*k)).changed() { acts.push(Act::Exec(format!("world.env({{ {k} = {v} }})"))); }
                    }
                });
                ui.separator();
                ui.horizontal(|ui| { ui.strong("Your changes"); if ui.button("Copy").clicked() { ctx.copy_text(ed.edits.join("\n")); } if ui.button("Clear").clicked() { ed.edits.clear(); } });
                ui.weak("Ask your agent to apply these to the scene file.");
                for l in ed.edits.iter().rev().take(30) { ui.monospace(l); }
            });
        });
        egui::Panel::bottom("console").default_size(150.0).resizable(true).show(&mut full, |ui| {
            let h = ui.available_height() - 28.0;
            egui::ScrollArea::vertical().max_height(h).stick_to_bottom(true).auto_shrink(false).show(ui, |ui| for (l, t) in &ed.log { ui.colored_label(match *l { "error" => egui::Color32::from_rgb(255, 110, 100), "warn" => egui::Color32::from_rgb(240, 200, 90), "in" => egui::Color32::from_rgb(130, 190, 255), _ => egui::Color32::LIGHT_GRAY }, egui::RichText::new(t).monospace()); });
            let r = ui.add(egui::TextEdit::singleline(&mut ed.code).hint_text("Luau, e.g. world.find(\"player\").pos").desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
            if r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) && let Some(h) = ed.history.last() { ed.code = h.clone(); }
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !ed.code.trim().is_empty() {
                let c = std::mem::take(&mut ed.code);
                ed.history.push(c.clone());
                ed.log.push(("in", format!("> {c}")));
                acts.push(Act::Exec(c));
                r.request_focus();
            }
        });
    });
    if run != running { play(world, run); }
    for a in acts { act(world, a); }
}

fn play(world: &mut World, on: bool) {
    world.resource_mut::<Running>().0 = on;
    // Playing hands the camera and mouse back to the game.
    world.resource_mut::<Editor>().fly = !on;
    if on { world.resource_mut::<Time<Virtual>>().unpause(); } else { world.resource_mut::<Time<Virtual>>().pause(); release_mouse(world); }
}

fn release_mouse(world: &mut World) {
    for mut c in world.query_filtered::<&mut CursorOptions, With<PrimaryWindow>>().iter_mut(world) { c.grab_mode = CursorGrabMode::None; c.visible = true; }
}

fn act(world: &mut World, a: Act) {
    match a {
        Act::Exec(c) => {
            let r = script::exec(world, &c, Duration::from_secs(20));
            let line = match r { Ok(s) if s.is_empty() || s == "nil" => return, Ok(s) => ("print", s), Err(e) => ("error", e) };
            world.resource_mut::<Editor>().log.push(line);
        }
        Act::Reload(scene) => reload(world, scene),
        Act::Select(e) => select(world, e),
        Act::Move(e, t) => { if let Some(mut x) = world.get_mut::<Transform>(e) { *x = t; } }
    }
}

fn select(world: &mut World, e: Option<Entity>) {
    let old: Vec<Entity> = world.query_filtered::<Entity, With<TransformGizmoFocus>>().iter(world).collect();
    for o in old { world.entity_mut(o).remove::<TransformGizmoFocus>(); }
    let e = e.filter(|e| world.get_entity(*e).is_ok());
    let before = e.and_then(|e| world.get::<Transform>(e).copied());
    if let Some(e) = e { world.entity_mut(e).insert(TransformGizmoFocus); }
    let mut ed = world.resource_mut::<Editor>();
    ed.selected = e;
    ed.before = before;
}

fn reload(world: &mut World, scene: Option<String>) {
    select(world, None);
    let game = { let mut ed = world.resource_mut::<Editor>(); ed.scene = scene.clone(); ed.game.clone() };
    let view = world.query_filtered::<&Transform, With<crate::env::MainCamera>>().single(world).ok().copied();
    if let Err(e) = script::load_game(world, &game, scene.as_deref()) { world.resource_mut::<Editor>().log.push(("error", e)); }
    // Keep looking at the same spot while editing.
    if world.resource::<Editor>().fly && let (Some(v), Ok(mut t)) = (view, world.query_filtered::<&mut Transform, With<crate::env::MainCamera>>().single_mut(world)) { *t = v; }
}

fn keys(world: &mut World) {
    let k = world.resource::<ButtonInput<KeyCode>>();
    let (hide, fly, run, again) = (k.just_pressed(KeyCode::F1), k.just_pressed(KeyCode::F2), k.just_pressed(KeyCode::F5), k.just_pressed(KeyCode::F6));
    if hide { let mut e = world.resource_mut::<Editor>(); e.open = !e.open; }
    if fly { let mut e = world.resource_mut::<Editor>(); e.fly = !e.fly; }
    if run { let on = !world.resource::<Running>().0; play(world, on); }
    if again { let s = world.resource::<Editor>().scene.clone(); reload(world, s); }
    let fly = world.resource::<Editor>().fly;
    for mut s in world.query::<&mut FreeCameraState>().iter_mut(world) { if s.enabled != fly { s.enabled = fly; } }
}

/// Left click selects the object under the pointer, tested against the models' own triangles.
fn pick(world: &mut World, params: &mut bevy::ecs::system::SystemState<EguiContexts>) {
    let ed = world.resource::<Editor>();
    if !ed.open || !ed.fly || !world.resource::<ButtonInput<MouseButton>>().just_pressed(MouseButton::Left) { return; }
    let selected = ed.selected;
    if params.get_mut(world).is_ok_and(|mut c| c.ctx_mut().is_ok_and(|c| c.egui_wants_pointer_input())) { return; }
    let Some(p) = world.query_filtered::<&Window, With<PrimaryWindow>>().single(world).ok().and_then(|w| w.cursor_position()) else { return };
    let Some(r) = world.query_filtered::<(&Camera, &GlobalTransform), With<crate::env::MainCamera>>().single(world).ok().and_then(|(c, t)| c.viewport_to_world(t, p).ok()) else { return };
    let mut best: Option<(f32, Entity)> = None;
    for (e, m, t) in world.query::<(Entity, &script::world_api::ModelRef, &GlobalTransform)>().iter(world) {
        let inv = t.affine().inverse();
        let (o, d) = (inv.transform_point3(r.origin), inv.transform_vector3(*r.direction));
        // Slab test against the bounds first; only likely candidates are traced.
        let (a, b) = ((m.model.min - o) / d, (m.model.max - o) / d);
        let (near, far) = (a.min(b).max_element(), a.max(b).min_element());
        if far < near.max(0.0) || best.is_some_and(|b| near > b.0) { continue; }
        let k = d.length();
        if let Some(h) = ugeo::Bvh::new(&m.model.geo).raycast(o, d / k, 1e6) {
            let dist = h.t / k;
            if best.is_none_or(|b| dist < b.0) { best = Some((dist, e)); }
        }
    }
    let Some((_, mut e)) = best else { return };
    while let Some(p) = world.get::<ChildOf>(e) { e = p.parent(); }
    // Dragging a handle also starts with a click; the handle draws on top of the current selection.
    if selected != Some(e) { select(world, Some(e)); }
}

/// Bevy draws the handles with a second camera, whose separate buffer would hide the scene. The main
/// camera draws them instead.
fn match_overlay(main: Query<(Entity, Has<bevy::camera::visibility::RenderLayers>), With<crate::env::MainCamera>>, mut other: Query<&mut Camera, (With<Camera3d>, Without<crate::env::MainCamera>)>, mut c: Commands) {
    for (e, has) in &main {
        if !has { c.entity(e).insert(bevy::camera::visibility::RenderLayers::from_layers(&[0, HANDLES])); }
    }
    for mut o in &mut other { if o.is_active { o.is_active = false; } }
}

/// Writes finished drags down as code.
fn record(mut ed: ResMut<Editor>, mouse: Res<ButtonInput<MouseButton>>, q: Query<(&Transform, Option<&Name>)>, run: Res<Running>) {
    if run.0 || mouse.pressed(MouseButton::Left) { return; }
    let (Some(e), Some(b)) = (ed.selected, ed.before) else { return };
    let Ok((t, n)) = q.get(e) else { return };
    if *t == b { return; }
    let name = n.map_or("unnamed".into(), |n| n.to_string());
    let v = |v: Vec3| format!("vec3({}, {}, {})", (v.x * 1000.0).round() / 1000.0, (v.y * 1000.0).round() / 1000.0, (v.z * 1000.0).round() / 1000.0);
    let mut l = format!("{name} (was at {}):", v(b.translation));
    if t.translation != b.translation { l += &format!(" pos = {}", v(t.translation)); }
    if t.rotation != b.rotation { let (y, x, z) = t.rotation.to_euler(EulerRot::YXZ); l += &format!(" rot = {}", v(vec3(x.to_degrees(), y.to_degrees(), z.to_degrees()))); }
    if t.scale != b.scale { l += &format!(" scale = {}", v(t.scale)); }
    ed.edits.push(l);
    ed.before = Some(*t);
}

fn hot_reload(world: &mut World) {
    let mut ed = world.resource_mut::<Editor>();
    if ed.checked.elapsed() < Duration::from_millis(500) { return; }
    ed.checked = Instant::now();
    let n = crate::agent::newest_file(&ed.root, &ed.game);
    if n == ed.newest { return; }
    ed.newest = n;
    ed.scenes = crate::agent::scenes(&ed.root, &ed.game);
    ed.log.push(("print", "files changed, scene reloaded".into()));
    let s = ed.scene.clone();
    reload(world, s);
}

// ---------------------------------------------------------------- agent link

/// Accepts connections from this computer only, and only with the key written to `.ultra/live.json`.
fn listen(root: &Path, game: &str, tx: mpsc::Sender<Job>) -> std::io::Result<()> {
    let l = std::net::TcpListener::bind(("127.0.0.1", 0))?;
    let seed = std::hash::BuildHasher::hash_one(&std::collections::hash_map::RandomState::new(), std::process::id());
    let key = format!("{seed:016x}{:016x}", std::hash::BuildHasher::hash_one(&std::collections::hash_map::RandomState::new(), SystemTime::now()));
    let dir = root.join(".ultra");
    std::fs::create_dir_all(&dir)?;
    let file = dir.join("live.json");
    std::fs::write(&file, json!({"port": l.local_addr()?.port(), "key": key, "game": game}).to_string())?;
    #[cfg(unix)]
    std::fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (tx, key) = (tx.clone(), key.clone());
            std::thread::spawn(move || {
                let Ok(mut out) = s.try_clone() else { return };
                for line in BufReader::new(s).lines() {
                    let Ok(v) = line.map_err(drop).and_then(|l| serde_json::from_str::<Value>(&l).map_err(drop)) else { return };
                    if v["key"] != key.as_str() { return; }
                    let (a, b) = mpsc::channel();
                    if tx.send((v["op"].as_str().unwrap_or_default().into(), v["args"].clone(), a)).is_err() { return; }
                    let r = b.recv_timeout(Duration::from_secs(120)).unwrap_or(json!({"text": "the editor window did not answer", "error": true, "images": []}));
                    if writeln!(out, "{r}").is_err() { return; }
                }
            });
        }
    });
    Ok(())
}

fn serve_link(world: &mut World) {
    while let Ok((op, a, out)) = world.non_send::<Link>().0.try_recv() {
        let say = |t: String, e: bool| json!({"text": t, "error": e, "images": []});
        let sel = world.resource::<Editor>().selected.filter(|e| world.get_entity(*e).is_ok());
        let who = sel.map(|e| { let p = world.get::<Transform>(e).map_or(Vec3::ZERO, |t| t.translation); format!("selected by the user: {} at ({:.2}, {:.2}, {:.2}), get it with world.byId({})", world.get::<Name>(e).map_or("unnamed".into(), |n| n.to_string()), p.x, p.y, p.z, e.to_bits()) }).unwrap_or("nothing is selected".into());
        match op.as_str() {
            "exec" => {
                let c = a["code"].as_str().unwrap_or_default();
                world.resource_mut::<Editor>().log.push(("in", format!("agent> {c}")));
                let r = script::exec(world, c, Duration::from_secs(20));
                let _ = out.send(match r { Ok(t) => say(if t.is_empty() { "ok".into() } else { t }, false), Err(e) => say(format!("ERROR {e}"), true) });
            }
            "inspect" => {
                let edits = world.resource::<Editor>().edits.join("\n");
                let text = crate::agent::scene_summary(world);
                let _ = out.send(say(format!("{who}\n{}{text}", if edits.is_empty() { String::new() } else { format!("changes the user made by hand, not yet in the files:\n{edits}\n") }), false));
            }
            "look" => {
                world.spawn(Screenshot::primary_window()).observe(move |s: On<ScreenshotCaptured>| {
                    let _ = out.send(match s.image.clone().try_into_dynamic() {
                        Ok(i) => { let i = if i.width() > 1600 { i.thumbnail(1600, 1600) } else { i }; json!({"text": who, "error": false, "images": [crate::agent::jpeg64(&i)]}) }
                        Err(e) => json!({"text": format!("ERROR {e}"), "error": true, "images": []}),
                    });
                });
            }
            _ => { let _ = out.send(say(format!("ERROR `{op}` does not work on the open window; leave out `live`"), true)); }
        }
    }
}

/// Sends one request to an open editor window.
pub fn ask(root: &Path, op: &str, args: &Value) -> Result<Value, String> {
    let none = "no editor window is open. The user can start one with `./ultra edit <game>`; or leave out `live`";
    let v: Value = std::fs::read_to_string(root.join(".ultra/live.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).ok_or(none)?;
    let mut s = std::net::TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], v["port"].as_u64().unwrap_or(0) as u16)), Duration::from_secs(2)).map_err(|_| none)?;
    writeln!(s, "{}", json!({"key": v["key"], "op": op, "args": args})).map_err(|e| e.to_string())?;
    let mut l = String::new();
    BufReader::new(s).read_line(&mut l).map_err(|e| e.to_string())?;
    serde_json::from_str(&l).map_err(|_| none.into())
}
