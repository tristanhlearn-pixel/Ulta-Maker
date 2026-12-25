//! Ultra Maker's window: a start page with the user's games, and an editor for one of them. The game
//! itself runs in this window; thumbnails and previews are drawn by a second engine.
//!
//! Panels never touch the world while they draw. They push `Act`s, which run right after.
mod assets;
mod assistant;
mod camera;
mod edits;
mod hub;
mod link;
mod logic;
mod modeler;
mod panels;
mod shop;
mod theme;
mod worker;

pub use link::ask;

use crate::env::MainCamera;
use crate::script::{self, Owned, Running, world_api::ModelRef};
use bevy::gizmos::transform_gizmo::{TransformGizmoCamera, TransformGizmoFocus, TransformGizmoMode, TransformGizmoPlugin, TransformGizmoSettings, TransformGizmoSpace};
use bevy::camera::CameraOutputMode;
use bevy::prelude::*;
use bevy::render::render_resource::{BlendComponent, BlendFactor, BlendOperation, BlendState};
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use bevy_egui::{EguiContexts, EguiGlobalSettings, EguiPlugin, EguiPrimaryContextPass, PrimaryEguiContext, egui};
use edits::Edits;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Hub,
    Edit,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Bottom {
    Assets,
    Console,
    Assistant,
    Logic,
}

pub struct Exporting {
    game: String,
    pick: [bool; 3],
    lines: Vec<String>,
    done: Option<Result<Vec<PathBuf>, String>>,
    rx: Option<Mutex<mpsc::Receiver<Progress>>>,
}

pub enum Progress {
    Say(String),
    Done(Result<Vec<PathBuf>, String>),
}

pub struct NewGame {
    name: String,
    template: String,
    error: String,
}

pub struct NewAsset {
    kind: &'static str,
    name: String,
    error: String,
}

/// Something changed while the game ran, which goes with the game unless the user keeps it.
#[derive(Clone)]
pub struct Tried {
    key: String,
    was: Value,
    /// What the user reads: `buggy: speed 12 > 15`.
    text: String,
    field: String,
    value: Value,
    on: bool,
}

#[derive(Resource)]
pub struct Studio {
    root: PathBuf,
    page: Page,
    games: Vec<hub::Card>,
    game: Option<String>,
    scene: Option<String>,
    scenes: Vec<String>,
    playing: bool,
    /// The editing camera is in charge, not the game's.
    fly: bool,
    /// Hidden while the user looks around: what the player holds before the camera.
    tucked: Vec<Entity>,
    before_play: Option<Transform>,
    selected: Option<Entity>,
    before: Option<Transform>,
    about: Value,
    filter: String,
    bottom: Bottom,
    show_ui: bool,
    // Console
    code: String,
    history: Vec<String>,
    back: usize,
    log: Vec<(&'static str, String)>,
    unread: usize,
    // Hand edits
    edits: Edits,
    saved: Edits,
    undo: Vec<Edits>,
    redo: Vec<Edits>,
    tried: Vec<Tried>,
    logic: logic::Logic,
    shop: shop::Shop,
    /// What the scene calls its objects: crate#3.
    names: HashMap<Entity, String>,
    named: Option<Instant>,
    /// The game has stopped, and the user is asked which of them to keep.
    keeping: bool,
    env: Vec<(&'static str, &'static str, f32, f32, f32)>,
    // Assets
    assets: assets::Browser,
    tabs: Vec<assets::Tab>,
    /// 0 is the scene; tab n is `tabs[n - 1]`.
    tab: usize,
    thumbs: HashMap<String, Option<egui::TextureHandle>>,
    /// Pictures of things that have changed, shown until the new ones are drawn.
    old_thumbs: HashMap<String, egui::TextureHandle>,
    worker: worker::Worker,
    assistant: assistant::Assistant,
    modeler: Option<modeler::Modeler>,
    // Dialogs
    exporting: Option<Exporting>,
    connect: hub::Connect,
    new_game: Option<NewGame>,
    new_asset: Option<NewAsset>,
    leave: Option<Act>,
    toast: Option<(String, bool, Instant)>,
    // View
    over_view: bool,
    dragging: bool,
    /// The game asked to end.
    quit: bool,
    pivot_dist: f32,
    fly_speed: f32,
    frame: Option<(Vec3, f32)>,
    view: egui::Rect,
    /// A dialog, a menu or a text field has the user's attention; the scene and the game must wait.
    blocked: bool,
    typing: bool,
    /// The left button went down in the scene and is still held.
    held: bool,
    /// What the scene is drawn into: the picture, its size and its name for the panels.
    picture: Option<(Handle<Image>, UVec2, egui::TextureId)>,
    /// The one that takes over next, and whether the camera draws into it already.
    next: Option<(Handle<Image>, UVec2, bool)>,
    // Watching files
    newest: Option<SystemTime>,
    checked: Instant,
    frame_ms: f32,
    styled: bool,
}

/// "Quit" in a game that runs inside the editor. Returns false outside of it.
pub fn quit_game(world: &mut World) -> bool {
    let Some(mut s) = world.get_resource_mut::<Studio>() else { return false };
    s.quit = true;
    true
}

impl Studio {
    pub fn say(&mut self, level: &'static str, text: String) {
        if level == "error" && self.bottom != Bottom::Console { self.unread += 1; }
        self.log.push((level, text));
    }
    fn toast(&mut self, text: impl Into<String>, good: bool) {
        self.toast = Some((text.into(), good, Instant::now()));
    }
    /// Remembers the present state so it can be undone.
    fn step(&mut self) {
        if self.undo.last() != Some(&self.edits) { self.undo.push(self.edits.clone()); }
        if self.undo.len() > 200 { self.undo.remove(0); }
        self.redo.clear();
    }
    fn unsaved(&self) -> bool {
        self.edits != self.saved || self.tabs.iter().any(|t| t.dirty())
    }
    fn edits_file(&self) -> Option<PathBuf> {
        Some(self.root.join("games").join(self.game.as_ref()?).join("scenes").join(format!("{}.edits.luau", self.scene.as_ref()?)))
    }
}

/// What a panel asks for. Applied with full access to the world after drawing.
#[derive(Clone)]
pub enum Act {
    Open(String),
    Hub,
    Quit,
    Scene(String),
    Exec(String),
    Select(Option<Entity>),
    Move(Entity, Transform),
    /// Changes one spawn field of the selected entity and remembers it. The code makes it visible now.
    Field(String, Value, String),
    Env(&'static str, f32),
    Remove,
    Duplicate,
    Add(Value),
    Focus,
    Save,
    Undo,
    Redo,
    Play,
    Pause,
    Stop,
    Edit(String),
    /// Copies a library asset into the game.
    Own(String),
    /// Puts an asset into the scene, under a point of the view or in front of the camera.
    Drop(String, Option<(f32, f32)>),
    /// Adds a plain shape: its name and the Luau that makes it.
    Shape(String, &'static str),
    /// Adds something in front of the camera.
    AddHere(Value),
    /// Changes a value of a running script.
    Value(u64, String, Value),
    /// Moves the selection down onto what is below it.
    Ground,
    Continue,
    /// Opens a model where it was made: the modelling view or its file.
    OpenModel(String),
    /// Opens a model in the modelling view.
    Model(String),
    /// Makes a new shape, puts it in the scene and opens it.
    NewShape,
    /// Closes the modelling view, keeping the work or not.
    Shaped(bool),
    /// Drops unsaved changes.
    Forget,
    /// Keeps the place the running game has moved the selection to.
    KeepPlace,
    /// Keeps what is ticked of the things tried while playing, or none.
    Keep(bool),
    /// Undoes everything changed by hand on the selection.
    Reset,
    /// Gives the changes of the selection to everything made from the same prefab.
    Master,
}

pub fn install(app: &mut App, root: &Path, game: Option<String>, scene: Option<String>) {
    match link::listen(root) {
        Ok(l) => { app.insert_non_send(l); }
        Err(e) => eprintln!("agents cannot connect to this window: {e}"),
    }
    let env = vec![
        ("sunElevation", "Sun height", 45.0, -10.0, 90.0), ("sunAzimuth", "Sun direction", 35.0, 0.0, 360.0), ("sun", "Sun strength", 1.0, 0.0, 3.0), ("ambient", "Sky light", 0.8, 0.0, 4.0), ("exposure", "Exposure", 0.0, -4.0, 5.0), ("fog", "Fog", 0.0, 0.0, 0.1), ("clouds", "Clouds", 0.4, 0.0, 1.0),
        ("bloom", "Bloom", 0.12, 0.0, 1.0), ("contrast", "Contrast", 1.12, 0.5, 2.0), ("saturation", "Saturation", 1.08, 0.0, 2.0), ("temperature", "Temperature", 0.0, -1.0, 1.0), ("vignette", "Vignette", 0.0, 0.0, 1.0), ("grain", "Grain", 0.0, 0.0, 0.2), ("chroma", "Colour fringe", 0.0, 0.0, 1.0),
    ];
    app.insert_resource(Studio {
        root: root.into(), page: Page::Hub, games: hub::cards(root), game: None, scene, scenes: vec![], playing: false, fly: true, tucked: vec![], before_play: None, selected: None, before: None, about: Value::Null, filter: String::new(), bottom: Bottom::Assets, show_ui: true,
        code: String::new(), history: vec![], back: 0, log: vec![], unread: 0, edits: Edits::default(), saved: Edits::default(), undo: vec![], redo: vec![], tried: vec![], logic: Default::default(), shop: Default::default(), names: HashMap::new(), named: None, keeping: false, env,
        assets: Default::default(), tabs: vec![], tab: 0, thumbs: HashMap::new(), old_thumbs: HashMap::new(), worker: worker::Worker::new(root), assistant: assistant::Assistant::new(), modeler: None, connect: hub::Connect::new(root), exporting: None, new_game: None, new_asset: None, leave: None, toast: None,
        over_view: false, dragging: false, quit: false, pivot_dist: 10.0, fly_speed: 8.0, frame: None, view: egui::Rect::NOTHING, blocked: false, typing: false, held: false, picture: None, next: None, newest: None, checked: Instant::now(), frame_ms: 16.0, styled: false,
    });
    app.add_plugins((EguiPlugin::default(), TransformGizmoPlugin));
    // Before any camera exists, or the first one would take the panels.
    app.world_mut().resource_mut::<EguiGlobalSettings>().auto_create_primary_context = false;
    app.add_systems(Startup, |mut run: ResMut<Running>, mut grip: ResMut<TransformGizmoSettings>, cam: Query<Entity, With<MainCamera>>, mut c: Commands| {
        run.0 = false;
        grip.screen_scale_factor = 0.13;
        for e in &cam { c.entity(e).insert(TransformGizmoCamera); }
        // Panels get a camera of their own, laid over the scene: the scene's only covers the middle.
        c.spawn((
            PrimaryEguiContext, Camera2d, bevy::camera::visibility::RenderLayers::none(),
            Camera { order: 10, clear_color: ClearColorConfig::Custom(Color::NONE), output_mode: CameraOutputMode::Write { blend_state: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING), clear_color: ClearColorConfig::None }, ..default() },
        ));
    });
    if let Some(g) = game {
        // Let the window appear before a long load.
        app.add_systems(Last, move |w: &mut World, mut n: Local<u32>| { *n += 1; if *n == 5 { act(w, Act::Open(g.clone())); } });
    }
    app.add_systems(EguiPrimaryContextPass, draw);
    app.add_systems(Update, (quitting, keys, hands, camera::fly, modeler::run, modeler::lines, pick, link::serve, watch, record, logic::refresh, naming, assets::collect).chain());
    app.init_resource::<RealInput>().init_schedule(CursorBack);
    app.world_mut().resource_mut::<bevy::app::MainScheduleOrder>().insert_after(PostUpdate, CursorBack);
    app.add_systems(CursorBack, (cursor_out, view_setup).chain());
    app.add_systems(PreUpdate, cursor_in.after(bevy_egui::EguiPreUpdateSet::BeginPass).before(crate::ui::Clicks));
}

fn quitting(world: &mut World) {
    if std::mem::take(&mut world.resource_mut::<Studio>().quit) { act(world, Act::Stop); }
}

fn draw(world: &mut World, params: &mut bevy::ecs::system::SystemState<EguiContexts>) {
    let ctx = {
        let Ok(mut c) = params.get_mut(world) else { return };
        let Ok(c) = c.ctx_mut() else { return };
        c.clone()
    };
    let lines: Vec<_> = crate::logs::drain().into_iter().map(|l| (l.level, l.text)).collect();
    let dt = world.resource::<Time<Real>>().delta_secs();
    let mut acts = Vec::new();
    world.resource_scope(|world, mut s: Mut<Studio>| {
        let s = &mut *s;
        if !s.styled { theme::apply(&ctx); s.styled = true; }
        s.frame_ms += (dt * 1000.0 - s.frame_ms) * 0.05;
        let down = world.resource::<ButtonInput<MouseButton>>();
        s.held = (s.held || s.over_view && down.just_pressed(MouseButton::Left)) && down.pressed(MouseButton::Left);
        for (l, t) in lines { if l != "print" { eprintln!("{l} {t}"); } s.say(l, t); }
        let extra = s.log.len().saturating_sub(500);
        s.log.drain(..extra);
        s.assistant.poll();
        let mut full = egui::Ui::new(ctx.clone(), egui::Id::new("studio"), egui::UiBuilder::new().layer_id(egui::LayerId::background()).max_rect(ctx.content_rect()));
        match s.page {
            Page::Hub => hub::ui(s, &mut full, &mut acts),
            Page::Edit => panels::ui(world, s, &mut full, &mut acts),
        }
        hub::dialogs(s, &ctx, &mut acts);
        hub::connecting(s, &ctx);
        shop::ui(s, &ctx);
        s.blocked = s.keeping || s.shop.open || s.connect.open || s.exporting.is_some() || s.new_game.is_some() || s.new_asset.is_some() || s.leave.is_some() || egui::Popup::is_any_open(&ctx);
        s.typing = ctx.egui_wants_keyboard_input();
    });
    for a in acts { act(world, a); }
}

fn pause(world: &mut World, on: bool) {
    world.resource_mut::<Running>().0 = !on;
    // Time spent loading must not be simulated in one jump, nor what was left of the last step.
    world.resource_mut::<Time<Real>>().update();
    let mut f = world.resource_mut::<Time<Fixed>>();
    let left = f.overstep();
    f.discard_overstep(left);
    let mut t = world.resource_mut::<Time<Virtual>>();
    if on { t.pause() } else { t.unpause() }
}

pub(crate) fn release_mouse(world: &mut World) {
    for mut c in world.query_filtered::<&mut CursorOptions, With<PrimaryWindow>>().iter_mut(world) { if c.grab_mode != CursorGrabMode::None || !c.visible { c.grab_mode = CursorGrabMode::None; c.visible = true; } }
}

fn exec(world: &mut World, code: &str) -> Result<String, String> {
    if world.get_non_send::<script::Vm>().is_none() { return Err("open a game first".into()); }
    script::exec(world, code, Duration::from_secs(20))
}

fn act(world: &mut World, a: Act) {
    match a {
        Act::Open(g) => {
            let first = {
                let mut s = world.resource_mut::<Studio>();
                let list = crate::agent::scenes(&s.root, &g);
                if !s.games.iter().any(|c| c.name == g) { s.games = hub::cards(&s.root); }
                let want = s.scene.take().filter(|c| list.contains(c));
                s.scenes = list;
                s.page = Page::Edit;
                s.game = Some(g.clone());
                s.tabs.clear();
                s.tab = 0;
                s.thumbs.retain(|k, _| k.starts_with("game "));
                s.old_thumbs.clear();
                s.assets.stale = true;
                want
            };
            load(world, first, false);
            let mut s = world.resource_mut::<Studio>();
            s.newest = crate::agent::newest_file(&s.root, &g);
        }
        Act::Hub => {
            // Its picture on the start page is drawn while the user is there.
            {
                let s = world.resource::<Studio>();
                if let Some(g) = s.game.clone().filter(|g| !s.root.join("games").join(g).join("cover.jpg").is_file()) { s.worker.forget(""); s.worker.send(worker::Job { id: format!("game {g}"), op: "look", args: json!({"game": g, "size": [640, 360]}), urgent: true }); }
            }
            select(world, None);
            pause(world, true);
            release_mouse(world);
            script::unload(world);
            let mut s = world.resource_mut::<Studio>();
            s.page = Page::Hub;
            s.playing = false;
            (s.game, s.scene) = (None, None);
            s.tabs.clear();
            s.games = hub::cards(&s.root);
        }
        Act::Quit => { world.write_message(AppExit::Success); }
        Act::Scene(n) => load(world, Some(n), false),
        Act::Exec(c) => {
            let line = match exec(world, &c) { Ok(t) if t.is_empty() || t == "nil" => return, Ok(t) => ("print", t), Err(e) => ("error", e) };
            world.resource_mut::<Studio>().say(line.0, line.1);
        }
        Act::Select(e) => select(world, e),
        Act::Move(e, t) => { if let Some(mut x) = world.get_mut::<Transform>(e) { *x = t; } }
        Act::Field(f, v, code) => {
            note(world, &f, &v, None);
            let Some(e) = world.resource::<Studio>().selected else { return };
            // The definition follows, so the panel and a copy of the object show the new value.
            let note = format!("local e = world.byId({}) if not e then return nil end {code}", e.to_bits());
            if let Err(e) = exec(world, &note) { world.resource_mut::<Studio>().say("error", e); }
            remember(world, e, &f, &v);
            describe(world);
        }
        Act::Env(k, v) => {
            {
                let mut s = world.resource_mut::<Studio>();
                let n = json!((v as f64 * 10000.0).round() / 10000.0);
                if s.playing { s.try_out(Tried { key: "env".into(), was: Value::Null, text: format!("scene: {k}"), field: k.into(), value: n, on: true }); }
                else { if s.env_changed(k) { s.step(); } s.edits.env.insert(k.into(), n); }
            }
            if let Err(e) = exec(world, &format!("world.env({{ {k} = {v} }})")) { world.resource_mut::<Studio>().say("error", e); }
        }
        Act::Remove => {
            let Some(e) = world.resource::<Studio>().selected else { return };
            let key = key_of(world);
            let was = was_of(world);
            { let mut s = world.resource_mut::<Studio>(); s.step(); s.edits.place(&key, &was); s.edits.remove(&key); }
            let _ = exec(world, &format!("world.byId({}):destroy()", e.to_bits()));
            select(world, None);
            if key.starts_with('+') { refresh_keys(world); }
        }
        Act::Duplicate => {
            let Some(e) = world.resource::<Studio>().selected else { return };
            let code = format!("local e = world.byId({}) local f = rawget(e, \"_from\") if not f then return nil end local d = {{}} for _, k in {{ \"model\", \"params\", \"material\", \"light\", \"tags\", \"body\", \"script\", \"scripts\", \"data\", \"shadows\" }} do d[k] = f.def[k] end if f.what and __engine.exists(\"prefabs\", f.what) then d = {{ prefab = f.what, params = f.def.params }} end d.name = e.name d.pos = e.pos + vec3(1, 0, 0) d.rot = e.rot d.scale = e.scale return d", e.to_bits());
            match value(world, &code) { Ok(v) if v.is_object() => act(world, Act::Add(v)), _ => world.resource_mut::<Studio>().toast("This was made by a script and cannot be copied here", false) }
        }
        Act::Add(def) => {
            let Some(m) = def.as_object().cloned() else { return };
            let n = { let mut s = world.resource_mut::<Studio>(); s.step(); s.edits.add.push(m.clone()); s.edits.add.len() };
            let mut inner = m.clone();
            let from = inner.remove("prefab").and_then(|p| p.as_str().map(edits::quote));
            let table = edits::luau(&Value::Object(inner));
            let code = format!("local e = {} rawset(e, \"_key\", \"+{n}\") return e.id", from.map_or(format!("world.spawn({table})"), |p| format!("world.spawn({p}, {table})")));
            match exec(world, &code).map(|t| t.parse::<f64>()) {
                Ok(Ok(id)) => select(world, Entity::try_from_bits(id as u64)),
                Ok(Err(_)) => {}
                Err(e) => { let mut s = world.resource_mut::<Studio>(); s.edits.add.pop(); s.say("error", e); s.toast("That could not be added; see the console", false); }
            }
        }
        Act::Focus => {
            let Some(e) = world.resource::<Studio>().selected else { return };
            let b = bounds(world, e);
            world.resource_mut::<Studio>().frame = Some(b);
        }
        Act::Save => save(world),
        Act::Undo => { let mut s = world.resource_mut::<Studio>(); if let Some(p) = s.undo.pop() { let now = std::mem::replace(&mut s.edits, p); s.redo.push(now.clone()); restore(world, now); } }
        Act::Redo => { let mut s = world.resource_mut::<Studio>(); if let Some(p) = s.redo.pop() { let now = std::mem::replace(&mut s.edits, p); s.undo.push(now.clone()); restore(world, now); } }
        Act::Play => {
            // A game always starts from the beginning, with the hand edits in it.
            let fresh = !world.resource::<Studio>().playing;
            if fresh {
                let from = world.query_filtered::<&Transform, With<MainCamera>>().single(world).ok().copied();
                let c = { let mut s = world.resource_mut::<Studio>(); s.before_play = from; s.tried.clear(); s.scene.clone() };
                load(world, c, true);
            }
            let mut s = world.resource_mut::<Studio>();
            (s.playing, s.fly, s.tab) = (true, false, 0);
            select(world, None);
            pause(world, false);
        }
        Act::Pause => { pause(world, true); release_mouse(world); world.resource_mut::<Studio>().fly = true; }
        Act::Stop => {
            { let mut s = world.resource_mut::<Studio>(); s.playing = false; s.fly = true; }
            release_mouse(world);
            let (c, from) = { let mut s = world.resource_mut::<Studio>(); (s.scene.clone(), s.before_play.take()) };
            // Back to where the user was looking from.
            if let Some(from) = from && let Ok(mut t) = world.query_filtered::<&mut Transform, With<MainCamera>>().single_mut(world) { *t = from; }
            load(world, c, true);
            let mut s = world.resource_mut::<Studio>();
            s.keeping = !s.tried.is_empty();
        }
        Act::KeepPlace => {
            let Some(t) = world.resource::<Studio>().selected.and_then(|e| world.get::<Transform>(e).copied()) else { return };
            let (y, x, z) = t.rotation.to_euler(EulerRot::YXZ);
            note(world, "pos", &edits::vec3(t.translation), None);
            note(world, "rot", &edits::vec3(vec3(x.to_degrees(), y.to_degrees(), z.to_degrees())), None);
            world.resource_mut::<Studio>().toast("Its place will be kept when you stop", true);
        }
        Act::Keep(yes) => {
            let mut s = world.resource_mut::<Studio>();
            s.keeping = false;
            let l: Vec<Tried> = std::mem::take(&mut s.tried).into_iter().filter(|t| yes && t.on).collect();
            if l.is_empty() { return; }
            s.step();
            for t in &l { if t.key == "env" { s.edits.env.insert(t.field.clone(), t.value.clone()); } else { s.edits.place(&t.key, &t.was); s.edits.set(&t.key, &t.field, t.value.clone()); } }
            s.toast(format!("Kept {} change{}", l.len(), if l.len() == 1 { "" } else { "s" }), true);
            let c = s.scene.clone();
            load(world, c, true);
        }
        Act::Reset => {
            let key = key_of(world);
            let mut s = world.resource_mut::<Studio>();
            if !s.edits.change.contains_key(&key) { return; }
            s.step();
            s.edits.change.remove(&key);
            let c = s.scene.clone();
            load(world, c, true);
        }
        Act::Master => {
            let key = key_of(world);
            let what = world.resource::<Studio>().about["prefab"].as_str().unwrap_or("").to_string();
            let old = script::exec(world, &format!("return __engine.edits(\"prefabs\", {}) ~= nil", edits::quote(&what)), Duration::from_secs(5)).is_ok_and(|t| t == "true");
            let mut m = if old { match value(world, &format!("return __engine.edits(\"prefabs\", {})", edits::quote(&what))) { Ok(Value::Object(m)) => m, _ => Default::default() } } else { Default::default() };
            let mut s = world.resource_mut::<Studio>();
            s.step();
            if !s.edits.to_master(&key, &mut m) { s.undo.pop(); return; }
            let Some(f) = s.game.as_ref().map(|g| s.root.join("games").join(g).join("prefabs").join(format!("{what}.edits.luau"))) else { return };
            let text = format!("-- Changes made by hand to every {what}, laid over prefabs/{what}.luau. Safe to edit or merge into it.\nreturn {}\n", edits::luau(&Value::Object(m)));
            if let Err(e) = std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(&f, text)) { s.toast(format!("Could not save: {e}"), false); return; }
            s.toast(format!("Every {what} has this now"), true);
            let c = s.scene.clone();
            load(world, c, true);
        }
        Act::Edit(id) => {
            assets::open(&mut world.resource_mut::<Studio>(), &id);
            knobs(world, &id);
        }
        Act::Own(id) => { assets::own(&mut world.resource_mut::<Studio>(), &id); knobs(world, &id); }
        Act::Drop(id, at) => drop_asset(world, &id, at),
        Act::Shape(n, code) => {
            // Inline shapes have no name to save, so each becomes a small model file of its own.
            let made = {
                let mut s = world.resource_mut::<Studio>();
                let Some(g) = s.game.clone() else { return };
                let dir = s.root.join("games").join(&g).join("models");
                let r = std::fs::create_dir_all(&dir).and_then(|_| { let f = dir.join(format!("{n}.luau")); if f.is_file() { Ok(()) } else { std::fs::write(f, format!("return function() return {code}:masks() end\n")) } });
                s.newest = crate::agent::newest_file(&s.root, &g);
                s.assets.stale = true;
                r
            };
            if let Err(e) = made { world.resource_mut::<Studio>().toast(format!("Could not write the model: {e}"), false); return; }
            let y = if n == "floor" { 0.0 } else { 0.5 };
            let p = ahead(world) + Vec3::Y * y;
            act(world, Act::Add(json!({"name": n, "model": n, "pos": edits::vec3(p)})));
        }
        Act::AddHere(mut d) => { let p = ahead(world) + Vec3::Y * 2.0; d["pos"] = edits::vec3(p); act(world, Act::Add(d)); }
        Act::Value(i, k, v) => {
            let Some(e) = world.resource::<Studio>().selected else { return };
            let n = world.resource::<Studio>().about["scripts"].as_array().into_iter().flatten().find(|s| s["index"] == json!(i)).and_then(|s| s["name"].as_str().map(String::from)).unwrap_or_default();
            if !n.is_empty() && n != "inline" { note(world, &format!("scripts.{n}.{k}"), &v, Some(&k)); }
            if let Err(e) = exec(world, &format!("world._setScript({}, {i}, {}, {})", e.to_bits(), edits::quote(&k), edits::luau(&v))) { world.resource_mut::<Studio>().say("error", e); }
            describe(world);
        }
        Act::Ground => {
            let Some(e) = world.resource::<Studio>().selected else { return };
            let Some(t) = world.get::<Transform>(e).copied() else { return };
            let (_, hit) = below(world, e);
            match hit { Some(y) => act(world, Act::Move(e, Transform { translation: t.translation + Vec3::Y * y, ..t })), None => world.resource_mut::<Studio>().toast("There is nothing below it", false) }
        }
        Act::Model(name) => {
            let (file, own) = { let s = world.resource::<Studio>(); (s.root.join("games").join(s.game.clone().unwrap_or_default()).join("models").join(format!("{name}.luau")), s.playing) };
            if own { act(world, Act::Stop); }
            match modeler::Modeler::open(&name, file) {
                Ok(m) => {
                    write_edits(world);
                    select(world, None);
                    { let mut s = world.resource_mut::<Studio>(); s.modeler = Some(m); s.tab = 0; }
                    modeler::stage(world);
                }
                Err(e) => world.resource_mut::<Studio>().toast(e, false),
            }
        }
        Act::OpenModel(name) => {
            let ours = { let s = world.resource::<Studio>(); std::fs::read_to_string(s.root.join("games").join(s.game.clone().unwrap_or_default()).join("models").join(format!("{name}.luau"))).is_ok_and(|t| modeler::is_ours(&t)) };
            act(world, if ours { Act::Model(name) } else { Act::Edit(format!("models/{name}")) });
        }
        Act::NewShape => {
            let name = {
                let mut s = world.resource_mut::<Studio>();
                let Some(g) = s.game.clone() else { return };
                let dir = s.root.join("games").join(&g).join("models");
                let name = (1..).map(|i| format!("shape{i}")).find(|n| !dir.join(format!("{n}.luau")).exists()).unwrap();
                if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join(format!("{name}.luau")), modeler::starter())) { s.toast(format!("Could not write the model: {e}"), false); return; }
                s.newest = crate::agent::newest_file(&s.root, &g);
                s.assets.stale = true;
                name
            };
            let p = ahead(world);
            act(world, Act::Add(json!({"name": name, "model": name, "pos": edits::vec3(p)})));
            act(world, Act::Model(name));
        }
        Act::Shaped(keep) => {
            if keep && let Some(Err(e)) = world.resource_mut::<Studio>().modeler.as_mut().map(|m| m.save()) { world.resource_mut::<Studio>().toast(e, false); return; }
            modeler::leave(world);
            let c = { let mut s = world.resource_mut::<Studio>(); s.newest = s.game.clone().and_then(|g| crate::agent::newest_file(&s.root, &g)); s.assets.stale = true; assets::outdate(&mut s); for t in &mut s.tabs { t.reread(); } s.scene.clone() };
            load(world, c, true);
        }
        Act::Continue => {
            let mut s = world.resource_mut::<Studio>();
            s.fly = false;
            s.tab = 0;
            select(world, None);
            let _ = exec(world, "if input._grabbed then input.grab(true) end return nil");
            pause(world, false);
        }
        Act::Forget => { let mut s = world.resource_mut::<Studio>(); s.edits = s.saved.clone(); s.tabs.clear(); s.tab = 0; }
    }
}

impl Studio {
    /// Remembers a change made while playing; a later one of the same kind takes its place.
    fn try_out(&mut self, t: Tried) {
        match self.tried.iter_mut().find(|x| x.key == t.key && x.field == t.field) { Some(x) => *x = t, None => self.tried.push(t) }
    }
}

/// Remembers a change to the selection: for good, or until the game stops if it is running.
fn note(world: &mut World, field: &str, v: &Value, short: Option<&str>) {
    let (key, was) = (key_of(world), was_of(world));
    let mut s = world.resource_mut::<Studio>();
    if key.is_empty() { s.toast("A script made this, so changes to it are not kept", false); return; }
    if s.playing {
        let name = s.about["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(&key).to_string();
        let words = match v { Value::Object(m) if m.contains_key("vec3") => m["vec3"].as_array().into_iter().flatten().map(|x| format!("{:.2}", x.as_f64().unwrap_or(0.0))).collect::<Vec<_>>().join(", "), Value::String(t) => t.clone(), Value::Number(n) => format!("{}", (n.as_f64().unwrap_or(0.0) * 1000.0).round() / 1000.0), v => v.to_string() };
        let label = short.unwrap_or(match field { "pos" => "place", "rot" => "rotation", f => f });
        s.try_out(Tried { text: format!("{name}: {label} = {words}"), key, was, field: field.into(), value: v.clone(), on: true });
    } else {
        s.step();
        s.edits.place(&key, &was);
        s.edits.set(&key, field, v.clone());
    }
}

/// Fills in the numbers an open file can be tried with.
fn knobs(world: &mut World, id: &str) {
    let Some((kind, name)) = id.split_once('/') else { return };
    let key = match kind { "models" | "prefabs" => "params", "fx" => "uniforms", _ => return };
    let code = format!("local d = __engine.load({}, {}) local o = {{}} if type(d) == \"table\" then for k, v in d.{key} or {{}} do if type(v) == \"number\" then o[k] = v end end end return o", edits::quote(kind), edits::quote(name));
    let Ok(Value::Object(m)) = value(world, &code) else { return };
    if let Some(t) = world.resource_mut::<Studio>().tabs.iter_mut().find(|t| t.id == id) { t.knobs = m.into_iter().filter_map(|(k, v)| v.as_f64().map(|v| (k, v, v))).collect(); }
}

/// Writes a changed field into the definition the entity was spawned from.
fn remember(world: &mut World, e: Entity, field: &str, v: &Value) {
    let v = edits::luau(v);
    let set = match field.split_once('.') {
        Some((a, b)) => format!("d.{a} = table.clone(d.{a} or {{}}) d.{a}[{}] = {v}", edits::quote(b)),
        None => format!("d[{}] = {v}", edits::quote(field)),
    };
    let _ = exec(world, &format!("local e = world.byId({}) local f = e and rawget(e, \"_from\") if f then local d = table.clone(f.def) {set} f.def = d end return nil", e.to_bits()));
}

/// The first model a ray meets.
fn trace(world: &mut World, o: Vec3, d: Vec3, skip: Option<Entity>) -> Option<(f32, Entity)> {
    let mut best: Option<(f32, Entity)> = None;
    for (e, m, t, v) in world.query::<(Entity, &ModelRef, &GlobalTransform, &InheritedVisibility)>().iter(world) {
        if Some(e) == skip || !v.get() { continue; }
        let inv = t.affine().inverse();
        let (o, d) = (inv.transform_point3(o), inv.transform_vector3(d));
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
    best
}

/// A point of the view, in its own logical pixels, as a ray.
fn ray(world: &mut World, p: Vec2) -> Option<Ray3d> {
    world.query_filtered::<(&Camera, &GlobalTransform), With<MainCamera>>().single(world).ok().and_then(|(c, t)| c.viewport_to_world(t, p).ok())
}

/// Where a ray lands: a model, else the ground at height zero, else ten metres out.
fn landing(world: &mut World, r: Ray3d) -> (Vec3, Option<Entity>) {
    if let Some((t, e)) = trace(world, r.origin, *r.direction, None) { return (r.origin + *r.direction * t, Some(e)); }
    let t = -r.origin.y / r.direction.y;
    (r.origin + *r.direction * if t.is_finite() && t > 0.0 && t < 200.0 { t } else { 10.0 }, None)
}

/// A place for new things: what the middle of the view looks at.
fn ahead(world: &mut World) -> Vec3 {
    let v = world.resource::<Studio>().view;
    let p = if v.is_positive() { vec2(v.width() * 0.5, v.height() * 0.6) } else { vec2(400.0, 300.0) };
    ray(world, p).map_or(Vec3::ZERO, |r| landing(world, r).0)
}

/// How far down (negative) an object has to move to stand on what is under it.
fn below(world: &mut World, e: Entity) -> (Vec3, Option<f32>) {
    let t = world.get::<GlobalTransform>(e).copied().unwrap_or_default();
    let mut feet = t.translation();
    if let Some(m) = world.get::<ModelRef>(e) {
        let (lo, hi, a) = (m.model.min, m.model.max, t.affine());
        let c = a.transform_point3((lo + hi) * 0.5);
        feet = vec3(c.x, (0..8).map(|i| a.transform_point3(Vec3::select(BVec3::new(i & 1 > 0, i & 2 > 0, i & 4 > 0), hi, lo)).y).fold(f32::MAX, f32::min), c.z);
    }
    // Starting a little higher finds the floor something has sunk into.
    let hit = trace(world, feet + Vec3::Y * 0.5, Vec3::NEG_Y, Some(e)).map(|h| 0.5 - h.0);
    (feet, hit)
}

fn drop_asset(world: &mut World, id: &str, at: Option<(f32, f32)>) {
    let Some((kind, name)) = id.split_once('/') else { return };
    let r = at.and_then(|(x, y)| ray(world, vec2(x, y)));
    let (p, hit) = match r { Some(r) => landing(world, r), None => (ahead(world), None) };
    let short = name.rsplit('/').next().unwrap_or(name);
    match kind {
        "models" => {
            // Standing on the spot, wherever the model's own origin is.
            let low = value(world, &format!("return world.modelInfo({}).min.y", edits::quote(name))).ok().and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            act(world, Act::Add(json!({"name": short, "model": name, "pos": edits::vec3(p - Vec3::Y * low)})));
        }
        "prefabs" => act(world, Act::Add(json!({"prefab": name, "pos": edits::vec3(p)}))),
        "fx" => act(world, Act::Add(json!({"name": short, "fx": name, "pos": edits::vec3(p)}))),
        "materials" => {
            let Some(mut e) = hit else { world.resource_mut::<Studio>().toast("Drop a material on an object", false); return };
            while let Some(p) = world.get::<ChildOf>(e) { e = p.parent(); }
            select(world, Some(e));
            act(world, assets::material(name));
        }
        _ => act(world, Act::Edit(id.into())),
    }
}

impl Studio {
    /// Dragging a slider is one step to undo, not hundreds.
    fn env_changed(&self, k: &str) -> bool {
        self.undo.last().is_none_or(|u| u.env.get(k) == self.edits.env.get(k) || u.change != self.edits.change || u.add != self.edits.add)
    }
}

/// Runs code and returns its result as data.
fn value(world: &mut World, code: &str) -> Result<Value, String> {
    let Some(vm) = world.get_non_send::<script::Vm>() else { return Err("open a game first".into()) };
    let lua = vm.lua.clone();
    let f = lua.load(code).set_name("=editor").into_function().map_err(|e| e.to_string())?;
    let v: mlua::Value = script::limited(Duration::from_secs(10), || script::enter(world, || f.call(()))).map_err(|e| script::opts::plain(&e))?;
    Ok(edits::from_lua(&v))
}

/// The name under which the selected entity's changes are remembered; empty if it has none.
fn key_of(world: &mut World) -> String {
    let Some(e) = world.resource::<Studio>().selected else { return String::new() };
    value(world, &format!("return rawget(world.byId({}) or {{}}, \"_key\") or \"\"", e.to_bits())).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}

/// Where the scene itself puts the selected entity, before any change by hand.
fn was_of(world: &mut World) -> Value {
    let Some(e) = world.resource::<Studio>().selected else { return Value::Null };
    value(world, &format!("return rawget(world.byId({}) or {{}}, \"_was\")", e.to_bits())).unwrap_or(Value::Null)
}

/// After an added thing is removed, those behind it move up by one.
fn refresh_keys(world: &mut World) {
    let _ = exec(world, "local l = {} for _, e in world.all() do local k = rawget(e, \"_key\") if k and string.sub(k, 1, 1) == \"+\" then table.insert(l, e) end end table.sort(l, function(a, b) return tonumber(string.sub(a._key, 2)) < tonumber(string.sub(b._key, 2)) end) for i, e in l do rawset(e, \"_key\", \"+\" .. i) end return nil");
}

fn bounds(world: &World, e: Entity) -> (Vec3, f32) {
    let t = world.get::<GlobalTransform>(e).copied().unwrap_or_default();
    match world.get::<ModelRef>(e) {
        Some(m) => { let a = t.affine(); (a.transform_point3((m.model.min + m.model.max) * 0.5), a.transform_vector3((m.model.max - m.model.min) * 0.5).length()) }
        None => (t.translation(), 1.0),
    }
}

fn select(world: &mut World, e: Option<Entity>) {
    let old: Vec<Entity> = world.query_filtered::<Entity, With<TransformGizmoFocus>>().iter(world).collect();
    for o in old { world.entity_mut(o).remove::<TransformGizmoFocus>(); }
    let e = e.filter(|e| world.get_entity(*e).is_ok());
    let before = e.and_then(|e| world.get::<Transform>(e).copied());
    if let Some(e) = e { world.entity_mut(e).insert(TransformGizmoFocus); }
    let mut s = world.resource_mut::<Studio>();
    s.selected = e;
    s.before = before;
    describe(world);
}

/// Reads what the inspector shows about the selection.
fn describe(world: &mut World) {
    let v = match world.resource::<Studio>().selected { Some(e) => value(world, &format!("return world._describe({})", e.to_bits())).unwrap_or(Value::Null), None => Value::Null };
    world.resource_mut::<Studio>().about = v;
}

/// Loads a scene. `keep` continues with the present hand edits instead of those on disk.
fn load(world: &mut World, scene: Option<String>, keep: bool) {
    let same = world.resource::<Studio>().scene == scene && scene.is_some();
    let was = if keep || same { key_of(world) } else { String::new() };
    select(world, None);
    let Some(game) = world.resource::<Studio>().game.clone() else { return };
    if keep { write_edits(world); }
    let view = world.query_filtered::<&Transform, With<MainCamera>>().single(world).ok().copied();
    if let Err(e) = script::load_game(world, &game, scene.as_deref()) {
        let mut s = world.resource_mut::<Studio>();
        s.say("error", e);
        s.toast("The scene has an error; see the console", false);
    }
    pause(world, true);
    let name = value(world, "return world.scene()").ok().and_then(|v| v.as_str().map(String::from)).or(scene);
    let edits = name.as_ref().and_then(|n| script::load_value(world, "scenes", &format!("{n}.edits")).ok()).map(|v| Edits::from_json(&edits::from_lua(&v))).unwrap_or_default();
    let env = value(world, "return world.getEnv()").unwrap_or_default();
    let fly = {
        let mut s = world.resource_mut::<Studio>();
        s.scene = name;
        if !keep { s.saved = edits.clone(); s.edits = edits; s.undo.clear(); s.redo.clear(); }
        for x in &mut s.env { if let Some(v) = env[x.0].as_f64() { x.2 = v as f32; } }
        s.fly
    };
    if fly {
        if let (true, Some(v), Ok(mut t)) = (same, view, world.query_filtered::<&mut Transform, With<MainCamera>>().single_mut(world)) { *t = v; }
        else { frame_all(world); }
    }
    // The same thing stays selected, though it was made anew.
    if !was.is_empty() && let Ok(v) = value(world, &format!("for _, e in world.all() do if rawget(e, \"_key\") == {} then return e.id end end return nil", edits::quote(&was))) && let Some(id) = v.as_f64() { select(world, Entity::try_from_bits(id as u64)); }
}

/// Reads the scene's own names for its objects now and then, for the list of them.
fn naming(world: &mut World) {
    let s = world.resource::<Studio>();
    if s.page != Page::Edit || s.named.is_some_and(|t| t.elapsed() < Duration::from_millis(500)) { return; }
    let l = value(world, "return world._placed()").ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
    let all: Vec<(Entity, String)> = l.split(";;").filter_map(|l| { let mut f = l.split("||"); Some((Entity::try_from_bits(f.next()?.parse().ok()?)?, f.next()?.to_string())) }).collect();
    // A number only helps where there are several.
    let several: std::collections::HashSet<String> = all.iter().filter(|x| !x.1.ends_with("#1")).filter_map(|x| x.1.rsplit_once('#').map(|p| p.0.to_string())).collect();
    let mut s = world.resource_mut::<Studio>();
    s.names = all.into_iter().map(|(e, n)| { let n = match n.rsplit_once('#') { Some((a, _)) if !several.contains(a) => a.to_string(), Some((a, b)) => format!("{a} {b}"), None => n }; (e, n) }).collect();
    s.named = Some(Instant::now());
}

/// The player's weapon stays out of the picture while the camera is the user's.
fn hands(world: &mut World) {
    let s = world.resource::<Studio>();
    // Scripts may ask for the mouse while a scene is loaded; it is theirs only during play.
    if s.page != Page::Edit || s.fly { release_mouse(world); }
    let s = world.resource::<Studio>();
    if s.page != Page::Edit { return; }
    if s.fly {
        for e in crate::agent::in_hand(world) { world.entity_mut(e).insert(Visibility::Hidden); world.resource_mut::<Studio>().tucked.push(e); }
    } else if !s.tucked.is_empty() {
        for e in std::mem::take(&mut world.resource_mut::<Studio>().tucked) { if let Ok(mut e) = world.get_entity_mut(e) { e.insert(Visibility::Inherited); } }
    }
}

/// First look at a scene: the game's own camera if it has placed one, else everything at once.
fn frame_all(world: &mut World) {
    let moved = world.query_filtered::<&Transform, With<MainCamera>>().single(world).is_ok_and(|t| t.translation.distance(vec3(0.0, 2.0, 8.0)) > 0.1);
    if moved { world.resource_mut::<Studio>().pivot_dist = 8.0; return; }
    let list: Vec<Entity> = world.query_filtered::<Entity, (With<ModelRef>, With<Owned>)>().iter(world).filter(|e| !world.resource::<Studio>().tucked.contains(e)).collect();
    let mut all: Vec<(Vec3, f32)> = list.into_iter().map(|e| bounds(world, e)).collect();
    all.sort_by(|a, b| a.1.total_cmp(&b.1));
    // Grounds, walls and skies are far larger than what stands among them, and say little about it.
    let usual = all.get(all.len() / 2).map_or(0.0, |x| x.1);
    let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for (c, r) in all { if r < (usual * 6.0).min(60.0) { lo = lo.min(c - r); hi = hi.max(c + r); } }
    if lo.x > hi.x { return; }
    if let Ok(mut t) = world.query_filtered::<&mut Transform, With<MainCamera>>().single_mut(world) { t.rotation = Quat::from_euler(EulerRot::YXZ, 0.6, -0.42, 0.0); }
    world.resource_mut::<Studio>().frame = Some(((lo + hi) * 0.5, (hi - lo).length() * 0.3));
}

/// Brings the scene in line after undo or redo. Moves are applied directly; anything else reloads.
fn restore(world: &mut World, was: Edits) {
    let now = world.resource::<Studio>().edits.clone();
    let part = |m: Option<&Option<serde_json::Map<String, Value>>>| m.cloned().flatten().unwrap_or_default();
    let mut simple = now.add.len() == was.add.len();
    let mut code = String::new();
    let keys: std::collections::BTreeSet<&String> = now.change.keys().chain(was.change.keys()).collect();
    for k in keys {
        if now.change.get(k) == was.change.get(k) { continue; }
        let (a, b) = (part(now.change.get(k)), part(was.change.get(k)));
        for f in a.keys().chain(b.keys()) {
            if a.get(f) == b.get(f) || f == "was" { continue; }
            match (["pos", "rot", "scale"].contains(&f.as_str()), a.get(f)) { (true, Some(v)) => code += &format!("m[{}] = {{ {f} = {} }} ", edits::quote(k), edits::luau(v)), _ => simple = false }
        }
    }
    for (i, (a, b)) in now.add.iter().zip(&was.add).enumerate() {
        for f in a.keys().chain(b.keys()) {
            if a.get(f) == b.get(f) { continue; }
            match (["pos", "rot", "scale"].contains(&f.as_str()), a.get(f)) { (true, Some(v)) => code += &format!("m[\"+{}\"] = {{ {f} = {} }} ", i + 1, edits::luau(v)), _ => simple = false }
        }
    }
    if now.env != was.env { if now.env.len() >= was.env.len() { code += &format!("world.env({}) ", edits::luau(&Value::Object(now.env.clone()))); } else { simple = false; } }
    if simple {
        let _ = exec(world, &format!("local m = {{}} {code} for _, e in world.all() do local c = m[rawget(e, \"_key\") or \"\"] if c then for k, v in c do e[k] = v end end end return nil"));
        let sel = world.resource::<Studio>().selected;
        let t = sel.and_then(|e| world.get::<Transform>(e).copied());
        world.resource_mut::<Studio>().before = t;
        describe(world);
    } else {
        let c = world.resource::<Studio>().scene.clone();
        load(world, c, true);
    }
}

/// Puts the present edits on disk, where loading a scene finds them.
fn write_edits(world: &mut World) -> bool {
    let mut s = world.resource_mut::<Studio>();
    let Some(f) = s.edits_file() else { return true };
    let r = if s.edits.is_empty() { if f.is_file() { std::fs::remove_file(&f) } else { Ok(()) } } else if s.edits == s.saved && f.is_file() { Ok(()) } else { std::fs::write(&f, s.edits.to_luau()) };
    if let Err(e) = r { s.toast(format!("Could not save: {e}"), false); return false; }
    s.saved = s.edits.clone();
    // Our own writing is not a change to react to.
    s.newest = s.game.clone().and_then(|g| crate::agent::newest_file(&s.root, &g));
    true
}

fn save(world: &mut World) {
    let ok = write_edits(world);
    let mut s = world.resource_mut::<Studio>();
    let mut bad = None;
    for i in 0..s.tabs.len() {
        if !s.tabs[i].dirty() { continue; }
        match s.tabs[i].save() { Ok(()) => assets::preview(&mut s, i), Err(e) => bad = Some(e) }
    }
    if let Some(e) = bad { s.toast(e, false); } else if ok { s.toast("Saved", true); }
}

fn keys(world: &mut World) {
    if world.resource::<Studio>().page != Page::Edit { return; }
    let typing = world.resource::<Studio>().typing;
    if world.resource::<Studio>().blocked { return; }
    if world.resource::<Studio>().modeler.is_some() { return model_keys(world); }
    let k = world.resource::<RealInput>().keys.clone();
    let look = world.resource::<ButtonInput<MouseButton>>().pressed(MouseButton::Right);
    // A quick chord can begin and end within one slow frame.
    let held = |l: &[KeyCode]| l.iter().any(|c| k.pressed(*c) || k.just_pressed(*c) || k.just_released(*c));
    let ctrl = held(&[KeyCode::ControlLeft, KeyCode::ControlRight, KeyCode::SuperLeft, KeyCode::SuperRight]);
    let shift = held(&[KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let hit = |c| k.just_pressed(c);
    let (playing, fly, tab) = { let s = world.resource::<Studio>(); (s.playing, s.fly, s.tab) };
    let mut a = Vec::new();
    if hit(KeyCode::F5) { a.push(if playing { Act::Stop } else { Act::Play }); }
    if ctrl && hit(KeyCode::KeyS) { a.push(Act::Save); }
    // While a game runs, its own keys belong to it.
    if playing && !fly && (hit(KeyCode::F6)) { a.push(Act::Pause); }
    if hit(KeyCode::F11) { let mut s = world.resource_mut::<Studio>(); s.show_ui = !s.show_ui; }
    if fly && !typing && tab == 0 {
        if ctrl && hit(KeyCode::KeyZ) { a.push(if shift { Act::Redo } else { Act::Undo }); }
        if ctrl && hit(KeyCode::KeyY) { a.push(Act::Redo); }
        if ctrl && hit(KeyCode::KeyD) { a.push(Act::Duplicate); }
        if playing && !ctrl && hit(KeyCode::KeyK) { a.push(Act::KeepPlace); }
        if hit(KeyCode::Delete) || hit(KeyCode::Backspace) { a.push(Act::Remove); }
        if hit(KeyCode::Escape) { a.push(Act::Select(None)); }
        if !ctrl && !look {
            if hit(KeyCode::KeyF) { a.push(Act::Focus); }
            for (c, m) in [(KeyCode::KeyW, TransformGizmoMode::Translate), (KeyCode::KeyE, TransformGizmoMode::Rotate), (KeyCode::KeyR, TransformGizmoMode::Scale)] { if hit(c) { world.resource_mut::<TransformGizmoSettings>().mode = m; } }
            if hit(KeyCode::KeyX) { let mut g = world.resource_mut::<TransformGizmoSettings>(); g.space = if g.space == TransformGizmoSpace::World { TransformGizmoSpace::Local } else { TransformGizmoSpace::World }; }
        }
    }
    for x in a { act(world, x); }
}

fn model_keys(world: &mut World) {
    let k = world.resource::<RealInput>().keys.clone();
    let held = |l: &[KeyCode]| l.iter().any(|c| k.pressed(*c) || k.just_pressed(*c) || k.just_released(*c));
    let ctrl = held(&[KeyCode::ControlLeft, KeyCode::ControlRight, KeyCode::SuperLeft, KeyCode::SuperRight]);
    let shift = held(&[KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let mut s = world.resource_mut::<Studio>();
    if s.typing || !ctrl { return; }
    let Some(m) = &mut s.modeler else { return };
    if k.just_pressed(KeyCode::KeyZ) { m.undo(shift); }
    if k.just_pressed(KeyCode::KeyY) { m.undo(true); }
    if k.just_pressed(KeyCode::KeyS) {
        let r = m.save();
        s.newest = s.game.clone().and_then(|g| crate::agent::newest_file(&s.root, &g));
        match r { Ok(()) => s.toast("Saved", true), Err(e) => s.toast(e, false) }
    }
}

/// A click in the view selects what is under the pointer, tested against the models' own triangles.
fn pick(world: &mut World) {
    let s = world.resource::<Studio>();
    let alt = world.resource::<ButtonInput<KeyCode>>().any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    if s.page != Page::Edit || !s.fly || s.tab != 0 || !s.over_view || s.modeler.is_some() || alt || !world.resource::<ButtonInput<MouseButton>>().just_pressed(MouseButton::Left) { return; }
    let selected = s.selected;
    // The press was meant for a handle.
    if world.resource::<bevy::gizmos::transform_gizmo::TransformGizmoState>().hovered_axis.is_some() { return; }
    let Some(p) = world.query_filtered::<&Window, With<PrimaryWindow>>().single(world).ok().and_then(|w| w.cursor_position()) else { return };
    let Some(r) = ray(world, p) else { return };
    let best = trace(world, r.origin, *r.direction, None);
    let Some((_, mut e)) = best else { return };
    while let Some(p) = world.get::<ChildOf>(e) { e = p.parent(); }
    // Dragging a handle also starts with a click; the handle draws on top of the current selection.
    if selected != Some(e) { select(world, Some(e)); }
}

/// Finished drags become edits.
fn record(world: &mut World) {
    let s = world.resource::<Studio>();
    // In a running game things move by themselves; while it is paused only the user moves them.
    if s.playing && world.resource::<Running>().0 || world.resource::<ButtonInput<MouseButton>>().pressed(MouseButton::Left) { return; }
    let playing = s.playing;
    let (Some(e), Some(b)) = (s.selected, s.before) else { return };
    let Some(t) = world.get::<Transform>(e).copied() else { select(world, None); return };
    if t == b { return; }
    world.resource_mut::<Studio>().before = Some(t);
    if playing {
        if t.translation != b.translation { note(world, "pos", &edits::vec3(t.translation), None); }
        if t.rotation != b.rotation { let (y, x, z) = t.rotation.to_euler(EulerRot::YXZ); note(world, "rot", &edits::vec3(vec3(x.to_degrees(), y.to_degrees(), z.to_degrees())), None); }
        if t.scale != b.scale { note(world, "scale", &edits::vec3(t.scale), None); }
        return;
    }
    let (key, was) = (key_of(world), was_of(world));
    let mut s = world.resource_mut::<Studio>();
    if key.is_empty() { s.toast("A script made this, so the move will not be kept", false); return; }
    s.step();
    s.edits.place(&key, &was);
    if t.translation != b.translation { s.edits.set(&key, "pos", edits::vec3(t.translation)); }
    if t.rotation != b.rotation { let (y, x, z) = t.rotation.to_euler(EulerRot::YXZ); s.edits.set(&key, "rot", edits::vec3(vec3(x.to_degrees(), y.to_degrees(), z.to_degrees()))); }
    if t.scale != b.scale { s.edits.set(&key, "scale", edits::vec3(t.scale)); }
}

/// Reloads the scene when files change, whoever changed them.
fn watch(world: &mut World) {
    let mut s = world.resource_mut::<Studio>();
    if s.page != Page::Edit || s.checked.elapsed() < Duration::from_millis(400) { return; }
    s.checked = Instant::now();
    let Some(g) = s.game.clone() else { return };
    let n = crate::agent::newest_file(&s.root, &g);
    if n == s.newest { return; }
    s.newest = n;
    // The scene waits while a model is open; the model follows its own file.
    if let Some(m) = &mut s.modeler { m.reread(); return; }
    s.scenes = crate::agent::scenes(&s.root, &g);
    s.assets.stale = true;
    assets::outdate(&mut s);
    for t in &mut s.tabs { t.reread(); }
    for i in 0..s.tabs.len() { assets::preview(&mut s, i); }
    s.say("print", "files changed, scene reloaded".into());
    let (c, playing) = (s.scene.clone(), s.playing);
    // Unsaved moves survive somebody else's change to the code.
    let keep = s.edits != s.saved;
    load(world, c, keep);
    if playing { pause(world, false); }
}

/// The scene is drawn into a picture of its own, exactly as large as its place in the window, so that
/// screen effects and anti-aliasing see a whole frame.
fn view_setup(world: &mut World) {
    let Some(cam) = world.query_filtered::<Entity, With<MainCamera>>().iter(world).next() else { return };
    let Some(k) = world.query_filtered::<&Window, With<PrimaryWindow>>().iter(world).next().map(|w| w.scale_factor()) else { return };
    let s = world.resource::<Studio>();
    let want = (vec2(s.view.width(), s.view.height()) * k).round().max(vec2(16.0, 16.0)).min(vec2(8192.0, 8192.0)).as_uvec2();
    // Nobody sees the scene behind the start page or an open file.
    let show = s.page == Page::Edit && s.tab == 0 && s.view.is_positive();
    // A new picture passes through three frames: made, drawn into, shown. Until then the old one stays.
    if let Some((h, size, drawn)) = world.resource_mut::<Studio>().next.take() {
        if !drawn {
            world.entity_mut(cam).insert(bevy::camera::RenderTarget::Image(bevy::camera::ImageRenderTarget { handle: h.clone(), scale_factor: k }));
            if let Some(mut p) = world.get_mut::<Projection>(cam) { p.set_changed(); }
            world.resource_mut::<Studio>().next = Some((h, size, true));
        } else {
            let mut tex = world.resource_mut::<bevy_egui::EguiUserTextures>();
            let id = tex.add_image(bevy_egui::EguiTextureHandle::Strong(h.clone()));
            let old = world.resource_mut::<Studio>().picture.replace((h, size, id));
            if let Some((h, ..)) = old { world.resource_mut::<bevy_egui::EguiUserTextures>().remove_image(&h); }
        }
    } else if show && world.resource::<Studio>().picture.as_ref().is_none_or(|p| p.1 != want) {
        let mut im = Image::new_target_texture(want.x, want.y, bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb, None);
        im.asset_usage = bevy::asset::RenderAssetUsages::default();
        let h = world.resource_mut::<Assets<Image>>().add(im);
        world.resource_mut::<Studio>().next = Some((h, want, false));
    }
    let ready = { let s = world.resource::<Studio>(); s.picture.is_some() || s.next.as_ref().is_some_and(|n| n.2) };
    // The renderer leaves transparency undefined, which a panel would show. This keeps it opaque.
    if let Some(mut c) = world.get_mut::<Camera>(cam) && !matches!(c.output_mode, CameraOutputMode::Write { blend_state: Some(_), .. }) {
        let alpha = BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::One, operation: BlendOperation::Add };
        c.output_mode = CameraOutputMode::Write { blend_state: Some(BlendState { color: BlendComponent::REPLACE, alpha }), clear_color: ClearColorConfig::Custom(Color::BLACK) };
    }
    let on = show && ready;
    if world.get::<Camera>(cam).is_some_and(|c| c.is_active != on) {
        world.get_mut::<Camera>(cam).unwrap().is_active = on;
        crate::env::sky_probe(world, cam);
    }
    if world.get::<bevy::ui::IsDefaultUiCamera>(cam).is_none() { world.entity_mut(cam).insert(bevy::ui::IsDefaultUiCamera); }
    // The handles come with a camera of their own. It draws over the finished picture, so they are never
    // hidden by the object they move, nor touched by fog, bloom or anti-aliasing.
    let target = world.get::<bevy::camera::RenderTarget>(cam).cloned();
    let grip = on && world.resource::<Studio>().fly && world.resource::<Studio>().selected.is_some();
    let lens = world.get::<Projection>(cam).cloned();
    let fov = |p: Option<&Projection>| match p { Some(Projection::Perspective(p)) => Some((p.fov, p.near, p.aspect_ratio)), _ => None };
    let others: Vec<Entity> = world.query_filtered::<Entity, With<Camera3d>>().iter(world).filter(|e| *e != cam).collect();
    for e in others {
        let mut c = world.get_mut::<Camera>(e).unwrap();
        if c.is_active != grip { c.is_active = grip; }
        if matches!(c.clear_color, ClearColorConfig::Default) {
            c.clear_color = ClearColorConfig::Custom(Color::NONE);
            c.output_mode = CameraOutputMode::Write { blend_state: Some(BlendState::ALPHA_BLENDING), clear_color: ClearColorConfig::None };
            world.entity_mut(e).insert((Msaa::Sample4, bevy::core_pipeline::tonemapping::Tonemapping::None));
        }
        if let Some(l) = &lens && fov(Some(l)) != fov(world.get::<Projection>(e)) { world.entity_mut(e).insert(l.clone()); }
        if let Some(t) = &target && world.get::<bevy::camera::RenderTarget>(e).and_then(|t| t.as_image()) != t.as_image() {
            world.entity_mut(e).insert(t.clone());
            // Bevy measures a new target only when something else about the camera changes too.
            if let Some(mut p) = world.get_mut::<Projection>(e) { p.set_changed(); }
        }
    }
}

/// Everything that asks the window for the pointer means the scene, not the panels around it. During
/// the update the window answers in the scene's own coordinates.
fn cursor_in(mut s: ResMut<Studio>, mut keep: ResMut<RealInput>, mut win: Query<&mut Window, With<PrimaryWindow>>, mut keys: ResMut<ButtonInput<KeyCode>>) {
    let Ok(mut w) = win.single_mut() else { return };
    keep.cursor = w.cursor_position();
    keep.keys = keys.clone();
    if s.page != Page::Edit { return; }
    // Keys pressed in a dialog or a text field are not meant for the game.
    keep.hidden = s.blocked || s.typing;
    if keep.hidden { keys.reset_all(); }
    let Some(p) = keep.cursor else { return };
    let at = p - vec2(s.view.min.x, s.view.min.y);
    // Outside the scene there is no pointer, except while something is being dragged.
    s.over_view = s.tab == 0 && !s.blocked && s.view.contains(egui::pos2(p.x, p.y));
    let inside = s.over_view || s.held;
    w.bypass_change_detection().set_cursor_position(inside.then_some(at));
}

fn cursor_out(mut keep: ResMut<RealInput>, mut win: Query<&mut Window, With<PrimaryWindow>>, mut keys: ResMut<ButtonInput<KeyCode>>) {
    // Hidden for this frame only: what is held has to be known in the next one.
    if std::mem::take(&mut keep.hidden) { *keys = keep.keys.clone(); }
    if let Ok(mut w) = win.single_mut() { w.bypass_change_detection().set_cursor_position(keep.cursor); }
}

/// The window's own pointer and keys, before the game's view of them.
#[derive(Resource, Default)]
struct RealInput {
    cursor: Option<Vec2>,
    keys: ButtonInput<KeyCode>,
    hidden: bool,
}

#[derive(bevy::ecs::schedule::ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct CursorBack;
