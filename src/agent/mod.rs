//! What an AI agent can do with the engine. Each operation takes JSON and returns text plus images,
//! always including anything that went wrong meanwhile.
pub mod docs;
pub mod files;
pub mod find;
mod review;
pub mod history;
pub mod mcp;
mod perf;
pub mod place;
mod marks;
pub mod sheet;

use crate::app::{Engine, Root, TICK};
use crate::env::{self, EnvState, MainCamera};
use crate::script::{self, Owned, assets, world_api};
use crate::logs;
use base64::Engine as _;
use bevy::prelude::*;
use image::RgbaImage;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::Path;
use std::time::Duration;

#[derive(Default)]
pub struct Reply {
    pub text: String,
    pub images: Vec<Vec<u8>>,
    pub error: bool,
}

impl Reply {
    fn line(&mut self, s: impl AsRef<str>) {
        if !self.text.is_empty() {
            self.text.push('\n');
        }
        self.text += s.as_ref();
    }
    fn sheet(&mut self, v: Vec<(String, RgbaImage)>) {
        // Six panels is about as many as stay readable in one image.
        let mut v = v.into_iter().peekable();
        while v.peek().is_some() {
            self.images.push(sheet::encode(sheet::compose(v.by_ref().take(6).collect())));
        }
    }
    pub fn to_json(&self) -> Value {
        json!({"text": self.text, "error": self.error, "images": self.images.iter().map(|i| base64::engine::general_purpose::STANDARD.encode(i)).collect::<Vec<_>>()})
    }
}

type Out = Result<(), String>;

pub struct Session {
    engine: Option<Engine>,
    root: std::path::PathBuf,
    game: Option<String>,
    scene: Option<String>,
    /// Newest file change already loaded.
    stamp: Option<std::time::SystemTime>,
    /// What went wrong when the scene was loaded. It is repeated until it is mended, as the picture alone
    /// may look as if all were well.
    broken: Vec<logs::Entry>,
}

fn args<T: for<'a> Deserialize<'a>>(v: Value) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| format!("bad arguments: {e}"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Exec {
    code: String,
    game: Option<String>,
    scene: Option<String>,
    #[serde(default)]
    fresh: bool,
    /// Seconds of game time to run afterwards.
    #[serde(default)]
    run: f64,
    #[serde(default)]
    shot: bool,
}

#[derive(Deserialize, Clone)]
#[serde(untagged)]
enum View {
    Name(String),
    At { pos: [f32; 3], look: [f32; 3] },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Look {
    game: Option<String>,
    scene: Option<String>,
    asset: Option<String>,
    params: Option<Value>,
    entity: Option<String>,
    views: Option<Vec<View>>,
    mode: Option<String>,
    size: Option<[u32; 2]>,
    frames: Option<u32>,
    #[serde(default)]
    fresh: bool,
    #[serde(default)]
    high: bool,
    anim: Option<String>,
    distance: Option<f32>,
    /// Length of an effect strip.
    seconds: Option<f32>,
    /// One small picture, for the asset browser.
    #[serde(default)]
    thumb: bool,
    /// Writes the names of things onto the picture.
    #[serde(default)]
    names: bool,
    /// Lays a metre grid on the ground.
    #[serde(default)]
    grid: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlayArgs {
    game: Option<String>,
    scene: Option<String>,
    steps: Vec<Value>,
    #[serde(default = "yes")]
    fresh: bool,
    size: Option<[u32; 2]>,
    /// Steps for other players, each in an engine of their own, at the same time.
    #[serde(default)]
    guests: Vec<Vec<Value>>,
    /// Keeps to real time, as players on a network do.
    #[serde(default)]
    pace: bool,
}
fn yes() -> bool {
    true
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, default)]
struct Step {
    wait: Option<f64>,
    hold: Option<Value>,
    r#for: Option<f64>,
    tap: Option<Value>,
    press: Option<Value>,
    release: Option<Value>,
    look: Option<[f32; 2]>,
    cursor: Option<[f32; 2]>,
    wheel: Option<f32>,
    shot: Option<Value>,
    exec: Option<String>,
    log: Option<Value>,
    expect: Option<String>,
    until: Option<String>,
    /// Walks the player to an entity or a point.
    goto: Option<Value>,
    within: Option<f64>,
}

fn names(v: &Value) -> Result<Vec<String>, String> {
    let l: Vec<String> = match v {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a.iter().map(|x| x.as_str().map(String::from).ok_or("key names must be strings")).collect::<Result<_, _>>()?,
        _ => return Err("keys are a name or a list of names".into()),
    };
    match l.iter().find(|k| !world_api::known_key(k)) {
        Some(k) => Err(format!("unknown key \"{k}\". Use \"W\", \"Space\", \"Shift\", \"Ctrl\", \"E\", \"1\", \"Up\", \"Mouse1\", \"Mouse2\" and so on")),
        None => Ok(l),
    }
}

impl Session {
    pub fn new(root: &Path) -> Self {
        Session { engine: None, root: root.into(), game: None, scene: None, stamp: None, broken: vec![] }
    }

    pub fn run(&mut self, op: &str, a: Value) -> Reply {
        let mut r = Reply::default();
        logs::drain();
        let res = match op {
            "exec" => self.exec(a, &mut r),
            "look" => self.look(a, &mut r),
            "play" => self.play(a, &mut r),
            "inspect" => self.inspect(a, &mut r),
            "project" => self.project(a, &mut r),
            "files" => self.files(a, &mut r),
            "docs" => docs::op(&self.root, a, &mut r),
            _ => Err(format!("unknown operation {op}")),
        };
        if let Err(e) = res {
            r.error = true;
            r.line(format!("ERROR {e}"));
        }
        let l = logs::drain();
        if !l.is_empty() {
            r.line("--- log ---");
            for e in l.iter().take(40) {
                let t: String = e.text.chars().take(1500).collect();
                r.line(format!("{}{}{t}", match e.level { "print" => "", "warn" => "WARN ", _ => "ERROR " }, if e.count > 1 { format!("(x{}) ", e.count) } else { String::new() }));
            }
            if l.len() > 40 {
                r.line(format!("... {} more lines", l.len() - 40));
            }
        }
        if r.text.is_empty() {
            r.text = "ok".into();
        }
        r
    }

    fn newest(&self, game: &str) -> Option<std::time::SystemTime> {
        newest_file(&self.root, game)
    }

    fn only_game(&self) -> Option<String> {
        let v: Vec<String> = games(&self.root);
        (v.len() == 1).then(|| v[0].clone())
    }

    /// Makes sure the right game is loaded and up to date with the files on disk.
    fn open(&mut self, game: Option<String>, scene: Option<String>, fresh: bool, r: &mut Reply) -> Result<&mut Engine, String> {
        let game = game.or_else(|| self.game.clone()).or_else(|| self.only_game()).ok_or_else(|| format!("say which `game` to use: {}", games(&self.root).join(", ")))?;
        if self.engine.is_none() {
            let mut e = Engine::new(&self.root);
            let w = e.world();
            let soft = w.get_resource::<bevy::render::renderer::RenderAdapterInfo>().is_some_and(|i| i.device_type == wgpu::DeviceType::Cpu);
            w.resource_mut::<EnvState>().fast = soft;
            w.init_resource::<world_api::FakeMouse>();
            logs::drain();
            self.engine = Some(e);
        }
        let stamp = self.newest(&game);
        let changed = self.stamp != stamp;
        let other = self.game.as_ref() != Some(&game) || scene.is_some() && scene != self.scene;
        if fresh || changed || other || self.engine.as_mut().unwrap().world().get_non_send::<script::Vm>().is_none() {
            if self.game.as_ref() == Some(&game) && changed && !fresh && !other {
                r.line("(files changed: the scene was reloaded)");
            }
            if self.game.as_ref() == Some(&game) && scene.is_none() {
                // Stay in the scene being worked on.
            } else {
                self.scene = scene;
            }
            self.game = Some(game.clone());
            self.stamp = stamp;
            history::take(&self.root, &game, "changed");
            let e = self.engine.as_mut().unwrap();
            let before = logs::recent(400).len();
            self.broken.clear();
            if let Err(m) = script::load_game(e.world(), &game, self.scene.as_deref()) {
                self.broken.push(logs::Entry { level: "error", text: m.clone(), count: 1 });
                return Err(m);
            }
            // Let physics build its structures and `start` code settle.
            e.frame(TICK);
            e.frame(TICK);
            self.broken.extend(logs::recent(400).into_iter().skip(before).filter(|l| l.level == "error"));
        } else {
            for l in &self.broken { logs::push(l.level, format!("(still) {}", l.text)); }
        }
        Ok(self.engine.as_mut().unwrap())
    }

    fn exec(&mut self, a: Value, r: &mut Reply) -> Out {
        let a: Exec = args(a)?;
        let e = self.open(a.game, a.scene, a.fresh, r)?;
        let v = script::exec(e.world(), &a.code, Duration::from_secs(25))?;
        if !v.is_empty() {
            r.line(v);
        }
        for _ in 0..(a.run.clamp(0.0, 600.0) / TICK) as u32 {
            e.frame(TICK);
        }
        if a.shot {
            let k = settle(e, false);
            let im = e.capture(uvec2(960, 540), k)?;
            r.line(marks::light(&im));
            r.images.push(sheet::encode(im));
        }
        Ok(())
    }

    fn play(&mut self, a: Value, r: &mut Reply) -> Out {
        let a: PlayArgs = args(a)?;
        let pace = a.pace || !a.guests.is_empty();
        let root = self.root.clone();
        self.open(a.game.clone(), a.scene.clone(), a.fresh, r)?;
        let game = self.game.clone();
        let e = self.engine.as_mut().unwrap();
        if pace { crate::net::PATIENCE.store(300, std::sync::atomic::Ordering::Relaxed); }
        let guests: Vec<_> = a.guests.into_iter().map(|steps| {
            let (root, args) = (root.clone(), json!({"game": game, "scene": a.scene, "steps": steps, "pace": true, "size": a.size}));
            std::thread::spawn(move || mcp::Client::new(&root).call("play", args))
        }).collect();
        let size = a.size.map_or(uvec2(800, 450), UVec2::from);
        let mut shots = Vec::new();
        let mut t = 0.0f64;
        let mut fails = 0;
        let start = std::time::Instant::now();
        let mut clock = start;
        let sens = 0.12;
        for (i, s) in a.steps.into_iter().enumerate() {
            let n = i + 1;
            let raw = s.to_string();
            let s: Step = serde_json::from_value(s).map_err(|e| format!("step {n} {raw}: {e}. A step is one of: {{wait}}, {{hold, for}}, {{tap}}, {{press}}, {{release}}, {{look:[yaw,pitch], for}}, {{cursor:[x,y]}}, {{wheel}}, {{shot}}, {{exec}}, {{log}}, {{expect}}, {{until, for}}, {{goto, within, for}}"))?;
            let w = |e: String| format!("step {n}: {e}");
            let mut dur = s.wait.unwrap_or(0.0) + s.r#for.unwrap_or(0.0);
            let held = match &s.hold { Some(v) => names(v).map_err(w)?, None => vec![] };
            let tapped = match &s.tap { Some(v) => names(v).map_err(w)?, None => vec![] };
            for k in held.iter().chain(&tapped).chain(&match &s.press { Some(v) => names(v).map_err(w)?, None => vec![] }) {
                e.world().resource_mut::<world_api::FakeKeys>().0.push((k.clone(), true));
            }
            if let Some(v) = &s.release {
                for k in names(v).map_err(w)? { e.world().resource_mut::<world_api::FakeKeys>().0.push((k, false)); }
            }
            if let Some([x, y]) = s.cursor {
                // Fractions of the screen, from the top left.
                e.world().resource_mut::<world_api::FakeMouse>().cursor = Some(vec2(x, y) * size.as_vec2());
                e.resize(size);
            }
            if !tapped.is_empty() || !held.is_empty() || s.look.is_some() || s.wheel.is_some() || s.press.is_some() || s.release.is_some() {
                dur = dur.max(2.0 * TICK);
            }
            if s.until.is_some() && s.r#for.is_none() { dur = 10.0; }
            let goal = match &s.goto { None => None, Some(Value::Array(a)) if a.len() == 3 => Some(format!("vec3({}, {}, {})", a[0], a[1], a[2])), Some(Value::String(n)) => Some(format!("{n:?}")), Some(_) => return Err(w("goto takes the name of an entity or [x, y, z]".into())) };
            if goal.is_some() && s.r#for.is_none() { dur = 20.0; }
            let mut steer: Vec<String> = Vec::new();
            let ticks = (dur.min(600.0) / TICK).round() as u32;
            let mut met = s.until.is_none() && goal.is_none();
            for k in 0..ticks {
                if pace { let ahead = t - clock.elapsed().as_secs_f64(); if ahead > 0.0 { std::thread::sleep(Duration::from_secs_f64(ahead)); } else if ahead < -0.25 { clock = std::time::Instant::now() - Duration::from_secs_f64(t); } }
                {
                    let mut m = e.world().resource_mut::<world_api::FakeMouse>();
                    m.delta = s.look.map_or(Vec2::ZERO, |[y, p]| vec2(-y, -p) / sens / ticks as f32);
                    m.wheel = if k == 0 { s.wheel.unwrap_or(0.0) } else { 0.0 };
                }
                if let Some(g) = &goal {
                    let v = script::exec(e.world(), &format!("world._steer({g}, {})", s.within.unwrap_or(1.5)), Duration::from_secs(5)).map_err(w)?;
                    let v = v.trim_matches('"').to_string();
                    if v == "there" { met = true; break; }
                    let (keys, turn) = v.split_once(';').unwrap_or(("", "0"));
                    let mut now = Vec::new();
                    for a in keys.split(' ').filter(|a| !a.is_empty()) { now.push(script::exec(e.world(), &format!("world._keyOf({a:?})"), Duration::from_secs(5)).map_err(w)?.trim_matches('"').to_string()); }
                    let mut f = e.world().resource_mut::<world_api::FakeKeys>();
                    for x in steer.iter().filter(|x| !now.contains(x)) { f.0.push((x.clone(), false)); }
                    for x in now.iter().filter(|x| !steer.contains(x)) { f.0.push((x.clone(), true)); }
                    steer = now;
                    let sens = 0.12;
                    e.world().resource_mut::<world_api::FakeMouse>().delta = vec2(-turn.parse::<f32>().unwrap_or(0.0), 0.0) / sens;
                }
                e.frame(TICK);
                t += TICK;
                if k == 0 {
                    for x in &tapped { e.world().resource_mut::<world_api::FakeKeys>().0.push((x.clone(), false)); }
                }
                if let Some(c) = &s.until && truthy(&script::exec(e.world(), c, Duration::from_secs(5)).map_err(w)?) { met = true; break; }
            }
            for x in steer.drain(..) { e.world().resource_mut::<world_api::FakeKeys>().0.push((x, false)); }
            if let Some(g) = &goal {
                e.world().resource_mut::<world_api::FakeMouse>().delta = Vec2::ZERO;
                e.frame(TICK);
                t += TICK;
                if met { r.line(format!("[{t:6.2}s] goto {g}: there")); } else { fails += 1; let why = script::exec(e.world(), &format!("world._stuck({g})"), Duration::from_secs(5)).unwrap_or_default(); r.line(format!("[{t:6.2}s] FAIL goto {g}: {}", why.trim_matches('"'))); }
            }
            if !held.is_empty() {
                for x in &held { e.world().resource_mut::<world_api::FakeKeys>().0.push((x.clone(), false)); }
                e.frame(TICK);
                t += TICK;
            }
            *e.world().resource_mut::<world_api::FakeMouse>() = world_api::FakeMouse { cursor: e.world().resource::<world_api::FakeMouse>().cursor, ..default() };
            if let Some(c) = &s.until {
                if met { r.line(format!("[{t:6.2}s] until {c}: reached")); } else { fails += 1; r.line(format!("[{t:6.2}s] FAIL until {c}: not reached in {dur:.1}s")); }
            }
            if let Some(c) = &s.exec {
                let v = script::exec(e.world(), c, Duration::from_secs(20)).map_err(w)?;
                if !v.is_empty() { r.line(format!("[{t:6.2}s] {v}")); }
            }
            if let Some(v) = &s.log {
                let list: Vec<String> = match v { Value::String(s) => vec![s.clone()], Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(), _ => return Err(w("log takes an expression or a list of them".into())) };
                let mut out = Vec::new();
                for c in list { out.push(format!("{c} = {}", script::exec(e.world(), &c, Duration::from_secs(5)).map_err(w)?)); }
                r.line(format!("[{t:6.2}s] {}", out.join("  ")));
            }
            if let Some(c) = &s.expect {
                let v = script::exec(e.world(), c, Duration::from_secs(5)).map_err(w)?;
                if truthy(&v) { r.line(format!("[{t:6.2}s] PASS {c}")); } else { fails += 1; r.line(format!("[{t:6.2}s] FAIL {c} (got {v})")); }
            }
            if let Some(v) = &s.shot {
                let l = v.as_str().map_or(format!("{t:.1}s"), |l| format!("{t:.1}s {l}"));
                let k = settle(e, false);
                let im = e.capture(size, k)?;
                let seen = marks::light(&im);
                if seen.contains(" - ") { r.line(format!("[{t:6.2}s] picture \"{l}\": {seen}")); }
                shots.push((l, im));
            }
        }
        r.line(format!("played {t:.2}s of game time in {:.1}s{}", start.elapsed().as_secs_f32(), if fails > 0 { format!("; {fails} check(s) FAILED") } else { String::new() }));
        r.error |= fails > 0;
        r.sheet(shots);
        // The others may still be busy; meanwhile this one has to go on answering them.
        for (i, g) in guests.into_iter().enumerate() {
            while !g.is_finished() { e.frame(TICK); std::thread::sleep(Duration::from_millis(8)); }
            let Ok(v) = g.join() else { return Err(format!("guest {} stopped unexpectedly", i + 1)) };
            r.line(format!("--- guest {} ---\n{}", i + 1, v["text"].as_str().unwrap_or_default()));
            r.error |= v["error"] == true;
            for x in v["images"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) { if let Ok(b) = base64::engine::general_purpose::STANDARD.decode(x) { r.images.push(b); } }
        }
        Ok(())
    }

    fn look(&mut self, a: Value, r: &mut Reply) -> Out {
        let a: Look = args(a)?;
        let e = self.open(a.game.clone(), a.scene.clone(), a.fresh, r)?;
        if let Some(id) = &a.asset {
            // "materials/*" or "fx/fire, fx/smoke": one small picture of each, side by side.
            if id.contains(['*', ',']) {
                let mut all = Vec::new();
                for p in id.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                    let (kind, want) = p.split_once('/').ok_or_else(|| format!("\"{p}\" is not like \"materials/*\""))?;
                    let (start, end) = want.split_once('*').unwrap_or((want, "\0"));
                    let hits: Vec<String> = script::list(e.world(), kind).into_iter().filter(|n| if end == "\0" { n == want } else { n.starts_with(start) && n.ends_with(end) }).map(|n| format!("{kind}/{n}")).collect();
                    if hits.is_empty() { return Err(format!("nothing matches {p}")); }
                    all.extend(hits);
                }
                if all.len() > 36 { return Err(format!("that is {} assets; at most 36 fit in one answer. Narrow it down, such as \"materials/m*\"", all.len())); }
                let small = Look { thumb: true, size: Some(a.size.unwrap_or([320, 240])), frames: a.frames.or(Some(3)), seconds: a.seconds, distance: a.distance, ..args(json!({}))? };
                let mut shots = Vec::new();
                for id in all {
                    let mut one = Reply::default();
                    match look_asset(e, &id, &small, &mut one) {
                        Ok(()) => if let Some(i) = one.images.first().and_then(|b| image::load_from_memory(b).ok()) { shots.push((id, i.to_rgba8())); },
                        Err(m) => r.line(format!("ERROR {id}: {m}")),
                    }
                }
                for c in shots.chunks(12) { r.images.push(sheet::encode(sheet::compose(c.to_vec()))); }
                return Ok(());
            }
            if let Some(name) = id.strip_prefix("sequences/") {
                let out = film(e, name, &a, r);
                // It moved things about, so the scene starts over next time.
                self.stamp = None;
                return out;
            }
            return look_asset(e, id, &a, r);
        }
        let views = match (&a.views, &a.entity) {
            (Some(v), _) => v.clone(),
            (None, Some(_)) => ["three-quarter", "front", "left", "top"].iter().map(|s| View::Name(s.to_string())).collect(),
            (None, None) => vec![View::Name("game".into())],
        };
        let bounds = match &a.entity {
            Some(n) => Some(entity_bounds(e.world(), n)?),
            None => None,
        };
        let size = a.size.map_or(if views.len() > 1 { uvec2(640, 400) } else { uvec2(960, 540) }, UVec2::from);
        let mode = Mode::set(e, a.mode.as_deref())?;
        let m = marks::Marks { names: a.names, grid: a.grid };
        let near = match (&bounds, &views[0]) { (Some(b), _) => (b.0 + b.1) * 0.5, (_, View::At { look, .. }) => Vec3::from(*look), _ => { let w = e.world(); w.query_filtered::<&Transform, With<MainCamera>>().single(w).map_or(Vec3::ZERO, |t| t.translation) } };
        let shots = marks::begin(e, m, near).and_then(|_| marked_views(e, &views, bounds, size, a.high, a.distance, m));
        marks::end(e, m);
        mode.restore(e);
        let shots = shots?;
        for (l, im, seen) in &shots { r.line(format!("{}{seen}", if l.is_empty() { String::new() } else { format!("{l}: ") })); let _ = im; }
        r.sheet(shots.into_iter().map(|(l, i, _)| (l, i)).collect());
        Ok(())
    }

    fn inspect(&mut self, a: Value, r: &mut Reply) -> Out {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct A { game: Option<String>, scene: Option<String>, entity: Option<String>, asset: Option<String>, tag: Option<String>, near: Option<[f32; 4]>, #[serde(default)] all: bool, #[serde(default)] performance: bool, #[serde(default)] placement: bool, logic: Option<Value>, size: Option<[u32; 2]> }
        let a: A = args(a)?;
        let e = self.open(a.game, a.scene, false, r)?;
        if a.performance { let small = e.world().resource::<EnvState>().fast; return perf::report(e, a.size.map_or(if small { uvec2(640, 360) } else { uvec2(1920, 1080) }, UVec2::from), r); }
        let w = e.world();
        if let Some(l) = a.logic {
            // `true` for all of it, a name for one thing in detail.
            let name = l.as_str().or(a.entity.as_deref()).map_or("nil".into(), |n| format!("{n:?}"));
            r.line(script::exec(w, &format!("world._logicText({name})"), Duration::from_secs(10))?.trim_matches('"').replace("\\n", "\n"));
            return Ok(());
        }
        if a.placement {
            let l = place::report(w, 40);
            if l.is_empty() { r.line("everything stands on something, and nothing is stuck in anything else"); }
            for l in l { r.line(l); }
            return Ok(());
        }
        if let Some(id) = a.asset {
            let (kind, name) = id.split_once('/').ok_or("`asset` looks like \"models/tree\"")?;
            if kind == "models" || kind == "files" {
                let n = if kind == "files" { id.as_str() } else { name };
                r.line(script::exec(w, &format!("world.modelInfo({n:?})"), Duration::from_secs(60))?);
            } else {
                r.line(script::exec(w, &format!("__engine.load({kind:?}, {name:?})"), Duration::from_secs(60))?);
            }
            return Ok(());
        }
        if let Some(n) = a.entity {
            r.line(script::exec(w, &format!(
                "(function() local e = world.find({n:?}) or error('no entity named {n}') local o = {{name=e.name, id=e.id, pos=e.worldPos, rot=e.rot, scale=e.scale, vel=e.vel, tags=e.tags, animation=e.animation}} for k, v in e do if type(v) ~= 'function' and string.sub(k, 1, 1) ~= '_' then o[k] = v end end o.scripts = {{}} for _, s in rawget(e, '_scripts') or {{}} do local x = {{}} for k, v in s do if type(v) ~= 'function' and string.sub(k, 1, 1) ~= '_' and k ~= 'entity' then x[k] = v end end o.scripts[s._name] = x end return o end)()"
            ), Duration::from_secs(5))?);
            return Ok(());
        }
        summary(w, a.tag, a.near, a.all, r);
        Ok(())
    }

    fn project(&mut self, a: Value, r: &mut Reply) -> Out {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct A { action: String, game: Option<String>, template: Option<String>, to: Option<u32>, path: Option<String>, text: Option<String>, kind: Option<String>, id: Option<String>, size: Option<String>, steps: Option<Vec<Value>> }
        let a: A = args(a)?;
        match a.action.as_str() {
            "list" => {
                for g in games(&self.root) {
                    let d = self.root.join("games").join(&g);
                    let mut kinds = BTreeMap::new();
                    for k in ["scenes", "models", "materials", "textures", "anims", "scripts", "prefabs", "fx", "sounds", "terrains", "ui", "files", "lib"] {
                        let n = count(&d.join(k));
                        if n > 0 { kinds.insert(k, n); }
                    }
                    r.line(format!("{g}: {}", kinds.iter().map(|(k, n)| format!("{n} {k}")).collect::<Vec<_>>().join(", ")));
                }
                if r.text.is_empty() { r.line("no games yet; use action \"new\""); }
                Ok(())
            }
            "new" => {
                let g = a.game.ok_or("`game` is the new game's folder name")?;
                let t = a.template.unwrap_or("empty".into());
                let to = new_game(&self.root, &g, &t, None)?;
                r.line(format!("created games/{g} from template {t}:"));
                let mut files = Vec::new();
                tree(&to, &to, &mut files);
                r.line(files.join("\n"));
                history::take(&self.root, &g, "created");
                self.game = Some(g);
                self.scene = None;
                self.stamp = None;
                Ok(())
            }
            "check" => self.check(a.game, r),
            "review" => review::run(self, a.game, a.steps, r),
            "find" | "get" => {
                let g = a.game.or_else(|| self.game.clone()).or_else(|| self.only_game()).filter(|g| self.root.join("games").join(g).is_dir());
                find::op(&self.root, &a.action, g.map(|g| self.root.join("games").join(g)), a.text, a.kind, a.id, a.size, r)
            }
            "history" | "restore" => {
                let g = a.game.or_else(|| self.game.clone()).or_else(|| self.only_game()).ok_or("say which `game`")?;
                if a.action == "history" {
                    history::take(&self.root, &g, "changed");
                    let l = history::list(&self.root, &g, 30);
                    for (id, t) in &l { r.line(format!("{id}: {t}")); }
                    r.line("`restore` with `to` = a number brings that state back, all of it or one `path`; the present one is kept too");
                    return Ok(());
                }
                let to = a.to.ok_or("`to` is the number of a state from `history`")?;
                let l = history::restore(&self.root, &g, to, a.path.as_deref())?;
                r.line(if l.is_empty() { format!("nothing differs from state {to}") } else { format!("back to state {to}: {}", l.join(" ")) });
                Ok(())
            }
            k => Err(format!("unknown action \"{k}\". Use list, new, check, review, find, get, history or restore")),
        }
    }

    /// Builds every asset and draws it once, so mistakes in files nobody has used yet still show up.
    fn check(&mut self, game: Option<String>, r: &mut Reply) -> Out {
        let e = self.open(game, None, true, r)?;
        let (mut ok, mut bad) = (0, 0);
        let dir = e.world().resource::<script::Game>().dir.clone();
        for kind in ["textures", "materials", "models", "prefabs", "anims", "scripts", "fx", "sounds", "terrains", "sequences", "animators", "brains", "feel", "talks", "quests", "lang", "ui", "scenes"] {
            let mut own = Vec::new();
            tree(&dir.join(kind), &dir.join(kind), &mut own);
            for f in own.iter().filter_map(|f| f.strip_suffix(".luau")) {
                let Some(c) = check_code(kind, f) else { continue };
                match script::exec(e.world(), &c, Duration::from_secs(120)) {
                    Ok(_) => ok += 1,
                    Err(m) => { bad += 1; r.line(format!("FAIL {kind}/{f}: {m}")); }
                }
            }
        }
        // Shader mistakes only appear once something is drawn with them.
        let mats = script::list(e.world(), "materials");
        let mats: Vec<&String> = mats.iter().filter(|m| dir.join("materials").join(format!("{m}.luau")).is_file()).collect();
        let w = e.world();
        let hidden = hide_all(w);
        for (i, m) in mats.iter().enumerate() {
            let _ = script::exec(w, &format!("world.spawn({{name='__check', model=geo.sphere(0.4), material={m:?}, pos=vec3({}, {}, -6)}}) and nil", i as f32 % 8.0 - 3.5, (i / 8) as f32 - 1.5), Duration::from_secs(20));
        }
        let cam = w.query_filtered::<Entity, With<MainCamera>>().single(w).map_err(|e| e.to_string())?;
        let old = *w.get::<Transform>(cam).unwrap();
        w.entity_mut(cam).insert(Transform::IDENTITY);
        let im = e.capture(uvec2(640, 360), 1)?;
        let w = e.world();
        let _ = script::exec(w, "for _, e in world.all() do if e.name == '__check' then e:destroy() end end", Duration::from_secs(5));
        w.entity_mut(cam).insert(old);
        show_all(w, hidden);
        let wrong = place::report(e.world(), 12);
        if !wrong.is_empty() { r.line("placement in the first scene (give a thing `floating = true` if it belongs in the air):"); }
        for l in wrong { r.line(format!("  {l}")); }
        r.line(format!("{ok} files load, {bad} fail"));
        if !mats.is_empty() { r.images.push(sheet::encode(im)); }
        r.error = bad > 0;
        Ok(())
    }
}

/// Luau that builds one asset, failing if it cannot be.
fn check_code(kind: &str, name: &str) -> Option<String> {
    Some(match kind {
        "models" => format!("world.modelInfo({name:?}) and nil"),
        "materials" => format!("__engine.checkMaterial({name:?})"),
        "sounds" => format!("world.sound({name:?}, {{volume=0}}) and nil"),
        "lib" => format!("require({name:?}) and nil"),
        "files" => return None,
        k => format!("__engine.load({k:?}, {name:?}) and nil"),
    })
}

fn truthy(v: &str) -> bool {
    !matches!(v, "false" | "nil" | "")
}

/// Frames to render before a capture so temporal effects have converged.
fn settle(e: &mut Engine, high: bool) -> u32 {
    let s = e.world().resource::<EnvState>();
    match (s.fast, s.env.aa) { (true, _) if !high => 1, (_, env::Aa::Taa) => 10, _ => 3 }
}

/// When anything in a game or the library last changed.
pub fn newest_file(root: &Path, game: &str) -> Option<std::time::SystemTime> {
    fn walk(d: &Path, best: &mut Option<std::time::SystemTime>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            // Baked light is written by the engine itself.
            if e.file_name() == "baked" { continue; }
            if let Ok(m) = e.metadata() {
                if m.is_dir() { walk(&e.path(), best) }
                // Directory times count too, so deletions trigger a reload.
                if let Ok(t) = m.modified() { *best = (*best).max(Some(t)); }
            }
        }
    }
    let mut b = None;
    walk(&root.join("games").join(game), &mut b);
    walk(&script::library(root), &mut b);
    b
}

pub fn scenes(root: &Path, game: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(root.join("games").join(game).join("scenes")).into_iter().flatten().flatten().filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".luau").filter(|n| !n.ends_with(".edits"))?.to_string())).collect();
    v.sort();
    v
}

pub fn scene_summary(w: &mut World) -> String {
    let mut r = Reply::default();
    summary(w, None, None, false, &mut r);
    r.text
}

pub fn jpeg64(i: &image::DynamicImage) -> String {
    base64::engine::general_purpose::STANDARD.encode(sheet::encode(i.to_rgba8()))
}

/// Copies a template to a new game folder and gives it its title.
pub fn new_game(root: &Path, g: &str, t: &str, title: Option<&str>) -> Result<std::path::PathBuf, String> {
    if g.is_empty() || !g.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') { return Err("game names use letters, digits, - and _".into()); }
    let to = root.join("games").join(g);
    if to.exists() { return Err(format!("games/{g} already exists")); }
    let from = root.join("templates").join(t);
    if !from.is_dir() || t.contains(['/', '\\', '.']) {
        let mut have: Vec<String> = std::fs::read_dir(root.join("templates")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into()).collect();
        have.sort();
        return Err(format!("no template \"{t}\". Templates: {}", have.join(", ")));
    }
    copy(&from, &to).map_err(|e| e.to_string())?;
    let title = title.map_or_else(|| g.replace(['-', '_'], " "), Into::into);
    let f = to.join("game.luau");
    if let Ok(s) = std::fs::read_to_string(&f) { let _ = std::fs::write(&f, s.replacen("\"New game\"", &format!("{title:?}"), 1)); }
    Ok(to)
}

pub fn games(root: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(root.join("games")).into_iter().flatten().flatten().filter(|e| e.path().join("game.luau").is_file()).map(|e| e.file_name().to_string_lossy().into()).collect();
    v.sort();
    v
}

fn count(d: &Path) -> usize {
    let mut v = Vec::new();
    tree(d, d, &mut v);
    v.len()
}

pub fn tree(base: &Path, d: &Path, out: &mut Vec<String>) {
    let mut l: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect();
    l.sort();
    for p in l {
        if p.is_dir() { tree(base, &p, out) } else { out.push(p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/")) }
    }
}

pub fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let t = to.join(e.file_name());
        if e.path().is_dir() { copy(&e.path(), &t)? } else { std::fs::copy(e.path(), t)?; }
    }
    Ok(())
}

// ---------------------------------------------------------------- views

/// Debug drawing applied for the length of one look.
struct Mode {
    wire: bool,
    colliders: bool,
}

impl Mode {
    fn set(e: &mut Engine, m: Option<&str>) -> Result<Mode, String> {
        let r = match m {
            None | Some("lit") => Mode { wire: false, colliders: false },
            Some("wireframe") => Mode { wire: true, colliders: false },
            Some("colliders") => Mode { wire: false, colliders: true },
            Some(k) => return Err(format!("unknown mode \"{k}\". Use lit, wireframe or colliders")),
        };
        r.apply(e.world(), true);
        Ok(r)
    }
    fn apply(&self, w: &mut World, on: bool) {
        if self.wire { w.resource_mut::<bevy::pbr::wireframe::WireframeConfig>().global = on; }
        if self.colliders { crate::app::show_colliders(w, on); }
    }
    fn restore(self, e: &mut Engine) {
        self.apply(e.world(), false);
    }
}

fn direction(n: &str) -> Option<Vec3> {
    Some(match n {
        "front" => Vec3::NEG_Z, "back" => Vec3::Z, "left" => Vec3::NEG_X, "right" => Vec3::X, "top" => vec3(0.0, 1.0, 0.001), "bottom" => vec3(0.0, -1.0, 0.001),
        "three-quarter" => vec3(0.8, 0.55, -1.0), "three-quarter-back" => vec3(-0.8, 0.55, 1.0), "low" => vec3(0.7, 0.08, -1.0), "high" => vec3(0.6, 1.4, -0.8),
        _ => return None,
    })
}

fn render_views(e: &mut Engine, views: &[View], bounds: Option<(Vec3, Vec3)>, size: UVec2, high: bool, distance: Option<f32>) -> Result<Vec<(String, RgbaImage)>, String> {
    Ok(marked_views(e, views, bounds, size, high, distance, default())?.into_iter().map(|(l, i, _)| (l, i)).collect())
}

/// The same with names or a grid on them, and with words about where from and how bright.
fn marked_views(e: &mut Engine, views: &[View], bounds: Option<(Vec3, Vec3)>, size: UVec2, high: bool, distance: Option<f32>, m: marks::Marks) -> Result<Vec<(String, RgbaImage, String)>, String> {
    let w = e.world();
    let cam = w.query_filtered::<Entity, With<MainCamera>>().single(w).map_err(|e| e.to_string())?;
    let (old, old_p) = (*w.get::<Transform>(cam).unwrap(), w.get::<Projection>(cam).unwrap().clone());
    let mut out = Vec::new();
    let k = settle(e, high);
    let mut run = || -> Result<(), String> {
        for v in views {
            let (label, t) = match v {
                View::Name(n) if n == "game" => ("".to_string(), None),
                View::Name(n) => {
                    let d = direction(n).ok_or_else(|| format!("unknown view \"{n}\". Use game, front, back, left, right, top, bottom, three-quarter, three-quarter-back, low, high, or {{\"pos\":[x,y,z],\"look\":[x,y,z]}}"))?.normalize();
                    let (lo, hi) = bounds.unwrap_or_else(|| scene_bounds(e.world()));
                    let (c, rad) = ((lo + hi) * 0.5, ((hi - lo).length() * 0.5).max(0.05));
                    let dist = distance.unwrap_or(rad / (22.5f32.to_radians()).sin() * 1.05);
                    (n.clone(), Some(Transform::from_translation(c + d * dist).looking_at(c, Vec3::Y)))
                }
                View::At { pos, look } => (format!("from {},{},{}", pos[0].round(), pos[1].round(), pos[2].round()), Some(Transform::from_translation((*pos).into()).looking_at((*look).into(), Vec3::Y))),
            };
            let w = e.world();
            match t {
                Some(t) => { w.entity_mut(cam).insert((t, Projection::Perspective(PerspectiveProjection { fov: 45f32.to_radians(), near: 0.01, far: 20_000.0, ..default() }))); }
                None => { w.entity_mut(cam).insert((old, old_p.clone())); }
            }
            let mut im = e.capture(size, k)?;
            let w = e.world();
            let tf = world_api::world_tf(w, cam);
            let seen = format!("camera at {} facing {}; {}", vec3s(tf.translation.into()), vec3s((tf.matrix3 * bevy::math::Vec3A::NEG_Z).into()), marks::light(&im));
            marks::draw(e, m, &mut im);
            out.push((label, im, seen));
        }
        Ok(())
    };
    let r = run();
    e.world().entity_mut(cam).insert((old, old_p));
    r.map(|_| out)
}

/// World bounds of everything visible, ignoring sky-sized objects.
fn scene_bounds(w: &mut World) -> (Vec3, Vec3) {
    let mut b = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    let v: Vec<(Entity, Vec3, Vec3)> = w.query::<(Entity, &world_api::ModelRef)>().iter(w).map(|(e, m)| (e, m.model.min, m.model.max)).collect();
    for (e, lo, hi) in v {
        let (a, c) = corners(w, e, lo, hi);
        if (c - a).max_element() < 400.0 { b = (b.0.min(a), b.1.max(c)); }
    }
    if b.0.x > b.1.x { (Vec3::splat(-5.0), Vec3::splat(5.0)) } else { b }
}

fn corners(w: &World, e: Entity, lo: Vec3, hi: Vec3) -> (Vec3, Vec3) {
    let m = world_api::world_tf(w, e);
    (0..8).fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), i| { let p = m.transform_point3(Vec3::select(BVec3::new(i & 1 > 0, i & 2 > 0, i & 4 > 0), hi, lo)); (a.min(p), b.max(p)) })
}

fn entity_bounds(w: &mut World, name: &str) -> Result<(Vec3, Vec3), String> {
    let v: Vec<(Entity, String)> = w.query_filtered::<(Entity, &Name), With<Owned>>().iter(w).map(|(e, n)| (e, n.to_string())).collect();
    let Some((e, _)) = v.iter().find(|(_, n)| n == name) else {
        let mut n: Vec<String> = v.into_iter().map(|x| x.1).collect();
        n.sort();
        n.dedup();
        return Err(format!("no entity named \"{name}\". Names: {}", n.into_iter().take(40).collect::<Vec<_>>().join(", ")));
    };
    let mut b = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    let mut stack = vec![*e];
    while let Some(x) = stack.pop() {
        if let Some(m) = w.get::<world_api::ModelRef>(x) { let (lo, hi) = (m.model.min, m.model.max); let c = corners(w, x, lo, hi); b = (b.0.min(c.0), b.1.max(c.1)); }
        if let Some(c) = w.get::<Children>(x) { stack.extend(c.iter()); }
    }
    if b.0.x > b.1.x { let p: Vec3 = world_api::world_tf(w, *e).translation.into(); b = (p - 1.0, p + 1.0); }
    Ok(b)
}

/// What hangs on the game's camera and is showing, such as the weapon of a first-person game.
pub fn in_hand(w: &mut World) -> Vec<Entity> {
    let list: Vec<Entity> = w.query_filtered::<&Children, With<MainCamera>>().iter(w).flat_map(|c| c.iter()).collect();
    list.into_iter().filter(|e| w.get::<Owned>(*e).is_some() && w.get::<Visibility>(*e).is_some_and(|v| *v != Visibility::Hidden)).collect()
}

fn hide_all(w: &mut World) -> Vec<Entity> {
    let mut v: Vec<Entity> = w.query_filtered::<(Entity, &Visibility), (With<Owned>, Without<ChildOf>)>().iter(w).filter(|(_, v)| **v != Visibility::Hidden).map(|x| x.0).collect();
    v.extend(in_hand(w));
    for e in &v { w.entity_mut(*e).insert(Visibility::Hidden); }
    v
}
fn show_all(w: &mut World, v: Vec<Entity>) {
    for e in v { if let Ok(mut e) = w.get_entity_mut(e) { e.insert(Visibility::Inherited); } }
}

/// Plays a sequence in the scene and shows it as a strip of pictures.
fn film(e: &mut Engine, name: &str, a: &Look, r: &mut Reply) -> Out {
    let run = |e: &mut Engine, c: &str| script::exec(e.world(), c, Duration::from_secs(20));
    let len: f64 = run(e, &format!("(function() __seq = world.sequence({name:?}) return __seq.length end)()"))?.parse().map_err(|_| "the sequence has no length")?;
    let n = a.frames.unwrap_or(9).clamp(2, 24);
    let size = a.size.map_or(uvec2(480, 270), UVec2::from);
    let (mut shots, mut t) = (Vec::new(), 0.0);
    for i in 0..n {
        // The middle of each part, so the first is not black from fading in.
        let want = len * (i as f64 + 0.5) / n as f64;
        while t < want { e.frame(TICK); t += TICK; }
        let k = settle(e, false);
        shots.push((format!("{t:.1}s"), e.capture(size, k)?));
    }
    r.line(format!("{len:.1}s, {n} moments"));
    r.sheet(shots);
    Ok(())
}

/// Shows one asset by itself in a neutral studio, leaving the running scene untouched.
fn look_asset(e: &mut Engine, id: &str, a: &Look, r: &mut Reply) -> Out {
    let (kind, name) = id.split_once('/').ok_or("`asset` looks like \"models/tree\", \"materials/brick\", \"textures/brick\" or \"anims/run\"")?;
    let w = e.world();
    let hidden = hide_all(w);
    // Scripts of a prefab may make things and take over the camera; all of that goes again afterwards.
    let _ = script::exec(w, "__was = { rig = world.camera.rig, grab = input._grabbed } for _, e in world.all() do __was[e.id] = true end world.camera.rig = nil", Duration::from_secs(5));
    // Otherwise new ground would stream in around the studio and shade it.
    let ground = w.remove_resource::<crate::terrain::Terrain>();
    let saved = w.resource::<EnvState>().env.clone();
    w.resource_mut::<script::Running>().0 = false;
    {
        let mut s = w.resource_mut::<EnvState>();
        s.env = env::Env { gi: false, cloud_cover: 0.35, sun_azimuth: 40.0, sun_elevation: 42.0, top: vec3(0.20, 0.30, 0.46), horizon: vec3(0.50, 0.55, 0.60), ground: vec3(0.20, 0.19, 0.18), shadow_distance: 60.0, ..default() };
        // Most effects give off light, which a dark stage shows best.
        if kind == "fx" { s.env = env::Env { top: vec3(0.03, 0.04, 0.06), horizon: vec3(0.07, 0.08, 0.11), ground: Vec3::splat(0.03), sun_intensity: 0.55, cloud_cover: 0.0, ..s.env.clone() }; }
        s.dirty = true;
    }
    let mut res = || -> Out {
        let w = e.world();
        let par = a.params.as_ref().map_or("nil".into(), lua_literal);
        let run = |w: &mut World, c: String| script::exec(w, &c, Duration::from_secs(120));
        let size = a.size.map_or(uvec2(600, 420), UVec2::from);
        let shots = match kind {
            "models" | "files" | "prefabs" | "anims" => {
                let model = if kind == "files" { id } else { name };
                if kind == "anims" || a.anim.is_some() {
                    let (m, clip) = if kind == "anims" { (a.anim.as_deref().ok_or("to see an animation, give the model in `anim`: {asset:\"anims/run\", anim:\"hero\"}")?, name) } else { (model, a.anim.as_deref().unwrap()) };
                    run(w, format!("(function() local e = world.spawn({m:?}, {{name='__studio', params={par}, body=false}}) e:play({clip:?}, {{fade=0}}) end)()"))?;
                    run(w, "world.spawn({name='__floor', model=geo.plane(30, 30), material='#77787a rough=0.9'}) and nil".into())?;
                    let n = a.frames.unwrap_or(6).clamp(2, 24);
                    let len = w.query::<&crate::anim::Animator>().iter(w).filter_map(|x| x.clip_len(clip)).next().unwrap_or(1.0);
                    let b = entity_bounds(w, "__studio")?;
                    let v = [View::Name("three-quarter".into())];
                    let mut out = Vec::new();
                    for i in 0..n {
                        let mut s = render_views(e, &v, Some(b), a.size.map_or(uvec2(420, 460), UVec2::from), a.high, a.distance)?;
                        s[0].0 = format!("{:.2}s", i as f32 / n as f32 * len);
                        out.extend(s);
                        e.frame((len / n as f32) as f64);
                    }
                    r.line(format!("{clip}: {len:.2}s, {n} frames"));
                    out
                } else {
                    run(w, format!("world.spawn({model:?}, {{name='__studio', params={par}}}) and nil"))?;
                    let b = entity_bounds(w, "__studio")?;
                    run(w, format!("world.spawn({{name='__floor', model=geo.plane(400, 400), material='#77787a rough=0.9', pos=vec3(0, {}, 0)}}) and nil", b.0.y - 0.002))?;
                    r.line(run(w, if kind == "prefabs" { format!("'size ' .. tostring({})", vec3s(b.1 - b.0)) } else { format!("world.modelInfo({model:?}, {par})") })?);
                    let v = if a.thumb { vec![View::Name("three-quarter".into())] } else { a.views.clone().unwrap_or_else(|| ["three-quarter", "front", "right", "three-quarter-back"].iter().map(|s| View::Name(s.to_string())).collect()) };
                    let m = Mode::set(e, a.mode.as_deref())?;
                    let s = render_views(e, &v, Some(b), size, a.high, a.distance);
                    m.restore(e);
                    s?
                }
            }
            "fx" => {
                run(w, "world.spawn({name='__floor', model=geo.plane(200, 200), material='#46474a rough=0.95', body='static'}) and nil".into())?;
                // The empty stage, to tell the effect from it.
                let look_at = |d: f32| [View::At { pos: [d * 0.62, d * 0.42, -d * 0.75], look: [0.0, d * 0.14, 0.0] }];
                let thumb = a.size.map_or(uvec2(500, 380), UVec2::from);
                // Without a wished distance the picture closes in on where something happens.
                let auto = a.thumb || a.distance.is_none();
                let empty = if auto { render_views(e, &look_at(a.distance.unwrap_or(9.0)), None, thumb * 2, a.high, None)?.pop().map(|v| v.1) } else { None };
                let w = e.world();
                run(w, format!("(function() local e = world.spawn({{name='__fx'}}) __fx = world.fx({name:?}, {{uniforms={par}, pos=vec3(0, 0.3, 0)}}) end)()"))?;
                w.resource_mut::<script::Running>().0 = true;
                let n = a.frames.unwrap_or(6).clamp(2, 24);
                let total = a.seconds.unwrap_or(2.0).clamp(0.05, 60.0);
                let d = a.distance.unwrap_or(9.0);
                let v = look_at(d);
                let mut out = Vec::new();
                for i in 0..n {
                    // Earlier moments are closer together, where most effects do their work.
                    let at = |i: u32| (i as f32 / n as f32).powf(1.5) * total;
                    for _ in 0..(((at(i + 1) - at(i)) as f64 / TICK).round() as u32).max(1) { e.frame(TICK); }
                    let mut s = render_views(e, &v, None, if auto { thumb * 2 } else { thumb }, a.high, None)?;
                    s[0].0 = format!("{:.2}s", at(i + 1));
                    out.extend(s);
                }
                script::exec(e.world(), "__fx:destroy() __fx = nil", Duration::from_secs(5))?;
                match empty {
                    // The moment with the most going on says most about an effect.
                    Some(e) if a.thumb => out.into_iter().max_by_key(|(_, i)| differs([i], &e).0).map(|(l, i)| { let b = differs([&i], &e).1; (l, zoom(&i, b, thumb).0) }).into_iter().collect(),
                    Some(e) => {
                        let (sum, b) = differs(out.iter().map(|x| &x.1), &e);
                        if sum == 0 { r.line("Nothing visible happens in this time. Check rate or burst, life, size and color"); }
                        // An effect that is over needs no pictures of an empty floor.
                        let full = out.len();
                        while out.len() > 2 && differs([&out[out.len() - 1].1], &e).0 * 200 < sum { out.pop(); }
                        if out.len() < full && sum > 0 { r.line(format!("over after {}", out[out.len() - 1].0)); }
                        let mut part = 1.0;
                        let out = out.into_iter().map(|(l, i)| { let (z, p) = zoom(&i, b, thumb); part = p; (l, z) }).collect();
                        r.line(format!("each picture shows about {:.1} m from top to bottom, seen from {d} m away; set `distance` for a fixed view", 2.0 * d * 30f32.to_radians().tan() * part));
                        out
                    }
                    None => out,
                }
            }
            "post" => {
                // A small scene with depth, colour, light and shadow for the filter to work on.
                run(w, "(function() local V = vec3 local function s(n, m, mat, p, r) world.spawn({name='__' .. n, model=m, material=mat, pos=p, rot=r}) end s('f', geo.plane(80, 80), '#8a8478 rough=0.9', V(0, 0, 0)) s('a', geo.sphere(0.8, {segs=48}), '#c8402a rough=0.35', V(-1.5, 0.8, 0)) s('b', geo.box(1.4, 1.4, 1.4, {bevel=0.06}):masks(), '#e0b040 rough=0.5', V(0.6, 0.7, -0.6), V(0, 30, 0)) s('c', geo.cylinder(0.5, 2.4, {segs=32, bevel=0.03}), '#3a78b0 rough=0.4', V(2.4, 1.2, -2.5)) s('d', geo.torus(0.6, 0.2), '#4aa060 rough=0.4', V(0.2, 0.2, 1.5)) s('e', geo.box(12, 3, 0.4), '#9a8f86 rough=0.9', V(0, 1.5, -7)) s('g', geo.sphere(0.3), '#ffffff glow=6', V(-0.4, 0.4, 1.0)) end)()".into())?;
                run(w, format!("(function() local d = __engine.load('post', {name:?}) world.post('__look', d) for k, v in {par} or {{}} do world.postSet('__look', k, v) end end)()"))?;
                let out = render_views(e, &[View::At { pos: [0.4, 2.0, 5.6], look: [0.2, 0.7, -1.0] }], None, a.size.map_or(uvec2(960, 540), UVec2::from), a.high, None).map(|v| v.into_iter().map(|(_, i)| (name.to_string(), i)).collect());
                run(e.world(), "world.post('__look', nil)".into())?;
                out?
            }
            "sounds" => {
                let c = script::enter(w, || script::with(|w| crate::audio::clip(w, name))).map_err(|e| script::opts::plain(&e))?;
                let peak = c.data.iter().fold(0.0f32, |m, x| m.max(x.abs()));
                let rms = (c.data.iter().map(|x| x * x).sum::<f32>() / c.data.len() as f32).sqrt();
                r.line(format!("{:.2}s{}, peak {peak:.2}, average level {rms:.3}. Top: waveform. Bottom: frequencies from 40 Hz (bottom) to 18 kHz (top) over time.", c.data.len() as f32 / crate::audio::RATE as f32, if c.looped { ", looping" } else { "" }));
                vec![(name.to_string(), crate::audio::picture(&c))]
            }
            "materials" => {
                run(w, format!("__engine.checkMaterial({name:?})"))?;
                // Something to see through things: a wall of the same material would only hide itself.
                let clear = w.resource::<script::assets::Assets_>().mat_specs.get(name).is_some_and(|s| s.see_through());
                run(w, "world.material('__checker', {rough=0.8, surface=[[ let q = floor(c.wpos.xy * 2.5); let k = fract((q.x + q.y) * 0.5) * 2.0; s.albedo = mix(vec3<f32>(0.75, 0.72, 0.66), vec3<f32>(0.10, 0.16, 0.24), k); ]]}) and nil".into())?;
                run(w, format!("(function() local m = {name:?} local function s(n, g, p, r, mm) local e = world.spawn({{name=n, model=g, material=mm or m, pos=p, rot=r}}) if not mm then for k, v in {par} or {{}} do e:set(k, v) end end end s('__a', geo.sphere(0.5, {{segs=64}}):masks(), vec3(-1.15, 0.5, 0)) s('__b', geo.box(0.9, 0.9, 0.9, {{bevel=0.05, bevelSegs=3, segs=6}}):masks(), vec3(0.1, 0.45, 0), vec3(0, 28, 0)) s('__c', geo.torus(0.35, 0.15, {{segs=64, sides=24}}):rotate(vec3(70, 0, 0)):masks(), vec3(1.3, 0.5, 0)) s('__floor', geo.plane(40, 40), nil, nil, '#6b6c6e rough=0.9') s('__disc', geo.plane(1.1, 1.1):rotate(vec3(90, 0, 0)), vec3(-0.2, -50, 0)) s('__wall', geo.plane(5, 3):rotate(vec3(90, 0, 0)), vec3(0, 1.5, 1.6), vec3(0, 180, 0), {}) end)()", if clear { "'__checker'" } else { "nil" }))?;
                render_views(e, &[View::At { pos: [0.6, 1.3, -3.4], look: [0.05, 0.55, 0.0] }], None, a.size.map_or(uvec2(960, 540), UVec2::from), a.high, None)?.into_iter().map(|(_, i)| (name.to_string(), i)).collect()
            }
            "textures" => {
                let n = name.to_string();
                run(w, format!("(function() world.material('__t', {{texture={n:?}}}) for i, m in {{'albedo', 'normal', 'orm'}} do pcall(function() world.material('__' .. m, {{textures={{pic={n:?} .. ':' .. m}}, unlit=true, surface='s.albedo = pic(c.uv).rgb;'}}) world.spawn({{name='__p', model=geo.plane(1, 1):rotate(vec3(90, 0, 0)), material='__' .. m, pos=vec3((2 - i) * 1.05, 0, 0), rot=vec3(0, 180, 0)}}) end) end end)()"))?;
                r.line("albedo | normal (blue-ish) with height in alpha | red=occlusion green=roughness blue=metal");
                let old = e.world().resource::<EnvState>().env.clone();
                { let mut s = e.world().resource_mut::<EnvState>(); s.env = env::Env { sky: env::SkyKind::Color(Vec3::splat(0.05)), tonemap: bevy::core_pipeline::tonemapping::Tonemapping::None, bloom: 0.0, ..old }; s.dirty = true; }
                render_views(e, &[View::At { pos: [0.0, 0.0, -1.34], look: [0.0, 0.0, 0.0] }], None, a.size.map_or(uvec2(1500, 520), UVec2::from), a.high, None)?
            }
            k => return Err(format!("cannot preview \"{k}\"; use models, materials, textures, prefabs, anims, fx, post, sounds or files. Spawn anything else with exec and look at the scene")),
        };
        if a.thumb { r.sheet(shots.into_iter().map(|(_, i)| (String::new(), i)).collect()) } else { r.sheet(shots) }
        Ok(())
    };
    let out = res();
    let w = e.world();
    let _ = script::exec(w, "for _, e in world.all() do if not __was[e.id] then e:destroy() end end world.camera.rig = __was.rig if input._grabbed ~= __was.grab then input.grab(__was.grab) end __was = nil", Duration::from_secs(5));
    show_all(w, hidden);
    if let Some(g) = ground { w.insert_resource(g); }
    w.resource_mut::<script::Running>().0 = true;
    let mut s = w.resource_mut::<EnvState>();
    s.env = saved;
    s.dirty = true;
    out
}

/// How much pictures of an effect differ from the empty stage, and where: x, y, width, height. The few
/// stray sparks and the faint glow on the floor count little.
fn differs<'a>(list: impl IntoIterator<Item = &'a RgbaImage>, empty: &RgbaImage) -> (u64, [u32; 4]) {
    let (w, h) = empty.dimensions();
    let (mut sum, mut xs, mut ys) = (0u64, vec![0u64; w as usize], vec![0u64; h as usize]);
    for i in list {
        for (p, (x, y, q)) in i.pixels().zip(empty.enumerate_pixels()) {
            let d = (0..3).map(|k| p[k].abs_diff(q[k]) as u64).sum::<u64>();
            if d < 40 { continue; }
            sum += d;
            xs[x as usize] += d * d;
            ys[y as usize] += d * d;
        }
    }
    if sum == 0 { return (0, [0, 0, w, h]); }
    let range = |v: &[u64]| {
        let all: u64 = v.iter().sum();
        let at = |share: f64| { let mut s = 0; v.iter().position(|x| { s += x; s as f64 >= all as f64 * share }).unwrap_or(v.len() - 1) as u32 };
        (at(0.02), at(0.98))
    };
    let ((x0, x1), (y0, y1)) = (range(&xs), range(&ys));
    (sum, [x0, y0, x1 - x0 + 1, y1 - y0 + 1])
}

/// Cuts out a region with some air around it, in the shape of the wanted picture. Also tells what part of the height is left.
fn zoom(i: &RgbaImage, b: [u32; 4], size: UVec2) -> (RgbaImage, f32) {
    let shape = size.x as f32 / size.y as f32;
    let (cx, cy) = (b[0] as f32 + b[2] as f32 * 0.5, b[1] as f32 + b[3] as f32 * 0.5);
    let h = (b[3] as f32 * 1.35).max(b[2] as f32 * 1.35 / shape).clamp(i.height() as f32 * 0.3, i.height() as f32);
    let w = (h * shape).min(i.width() as f32);
    let x = (cx - w * 0.5).clamp(0.0, i.width() as f32 - w);
    let y = (cy - h * 0.5).clamp(0.0, i.height() as f32 - h);
    let cut = image::imageops::crop_imm(i, x as u32, y as u32, w as u32, h as u32).to_image();
    (image::imageops::resize(&cut, size.x, size.y, image::imageops::FilterType::Triangle), h / i.height() as f32)
}

fn vec3s(v: Vec3) -> String {
    format!("vec3({:.3}, {:.3}, {:.3})", v.x, v.y, v.z)
}

/// JSON value as Luau source. Three-number arrays become vectors where Luau code expects them.
pub fn lua_literal(v: &Value) -> String {
    match v {
        Value::Null => "nil".into(),
        Value::String(s) => format!("{s:?}"),
        Value::Array(a) => format!("{{{}}}", a.iter().map(lua_literal).collect::<Vec<_>>().join(", ")),
        Value::Object(o) => format!("{{{}}}", o.iter().map(|(k, v)| format!("[{k:?}] = {}", lua_literal(v))).collect::<Vec<_>>().join(", ")),
        v => v.to_string(),
    }
}

/// Compact scene listing: repeated objects are counted, not listed one by one.
fn summary(w: &mut World, tag: Option<String>, near: Option<[f32; 4]>, all: bool, r: &mut Reply) {
    let g = w.resource::<script::Game>().name.clone();
    let mut rows: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut tris = 0usize;
    let mut ents: Vec<(Entity, String)> = w.query_filtered::<(Entity, Option<&Name>), (With<Owned>, Without<ChildOf>)>().iter(w).map(|(e, n)| (e, n.map_or("unnamed".into(), |n| n.to_string()))).collect();
    ents.sort();
    let total = ents.len();
    let tagged: Option<Vec<f64>> = tag.as_ref().and_then(|t| script::exec(w, &format!("(function() local o = {{}} for _, e in world.all({t:?}) do table.insert(o, tostring(e.id)) end return table.concat(o, ' ') end)()"), Duration::from_secs(5)).ok()).map(|s| s.trim_matches('"').split(' ').filter_map(|x| x.parse().ok()).collect());
    for (e, n) in ents {
        // Streamed ground and scatter are summarised on their own line.
        if n == "unnamed" || n == "ground" && w.contains_resource::<crate::terrain::Terrain>() || n.starts_with("scatter ") { continue; }
        if tagged.as_ref().is_some_and(|t| !t.contains(&world_api::id(e))) { continue; }
        let p = w.get::<Transform>(e).map_or(Vec3::ZERO, |t| t.translation);
        if near.is_some_and(|[x, y, z, d]| p.distance(vec3(x, y, z)) > d) { continue; }
        let mut s = format!("({:.1}, {:.1}, {:.1})", p.x, p.y, p.z);
        if let Some(m) = w.get::<world_api::ModelRef>(e) {
            tris += m.model.geo.tri_count();
            let id = m.id.trim_end_matches('?');
            if id != n && !id.starts_with("inline") { s += &format!(" model {id}"); }
        }
        if let Some(b) = w.get::<avian3d::prelude::RigidBody>(e) { s += &format!(" {}", if w.get::<avian3d::prelude::Sensor>(e).is_some() { "sensor".into() } else { format!("{b:?}").to_lowercase() }); }
        if w.get::<PointLight>(e).is_some() || w.get::<SpotLight>(e).is_some() { s += " light"; }
        rows.entry(n).or_default().push(s);
    }
    let v = &w.resource::<EnvState>().env;
    r.line(format!("game {g}, {total} top-level entities, {tris} triangles at full detail; sun elevation {:.0} azimuth {:.0} intensity {:.2}, exposure {:+.1}, fog {:.4}", v.sun_elevation, v.sun_azimuth, v.sun_intensity, v.exposure, v.fog_density));
    let cam = w.query_filtered::<&Transform, With<MainCamera>>().single(w).map(|t| (t.translation, *t.forward())).unwrap_or_default();
    r.line(format!("camera at ({:.1}, {:.1}, {:.1}) facing ({:.2}, {:.2}, {:.2})", cam.0.x, cam.0.y, cam.0.z, cam.1.x, cam.1.y, cam.1.z));
    if let Some(t) = crate::terrain::stats(w) { r.line(t); }
    let cap = if all { 400 } else { 60 };
    let n = rows.len();
    for (name, v) in rows.into_iter().take(cap) {
        if v.len() > 3 && !all { r.line(format!("{name} x{}: {}, ...", v.len(), v[..2].join("; "))); } else { r.line(format!("{name}: {}", v.join("; "))); }
    }
    if n > cap { r.line(format!("... {} more names; filter with tag or near, or set all", n - cap)); }
}

/// Serves operations over stdin/stdout, one JSON object per line. This is the child process behind
/// the MCP server and the CLI.
pub fn serve(root: &Path) {
    let mut s = Session::new(root);
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(v) => s.run(v["op"].as_str().unwrap_or_default(), v["args"].clone()),
            Err(e) => Reply { text: format!("bad request: {e}"), error: true, ..Default::default() },
        };
        if writeln!(out, "{}", reply.to_json()).and_then(|_| out.flush()).is_err() {
            break;
        }
    }
}

#[allow(dead_code)]
fn root_of(w: &World) -> &Path {
    &w.resource::<Root>().0
}
#[allow(dead_code)]
type Unused = assets::Assets_;
