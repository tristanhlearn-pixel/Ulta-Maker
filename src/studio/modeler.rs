//! Modelling by hand: click faces, then extrude, inset, bevel, cut, move, turn or paint them. What is
//! stored is not a mesh but the steps, one line of Luau each, so that a person can change a number later
//! and an AI can read the model and carry on with it.
use super::{Act, Studio, edits, theme};
use crate::env::MainCamera;
use crate::script::{self, geo_api::P};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::egui::{self, RichText, vec2 as size};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;
use ugeo::poly::Poly;

const HEAD: &str = "-- Made in the modelling view: every line is a step. Change numbers, add or remove lines, then open it again.";

/// The steps as they were, for undo.
type Saved = (String, Vec<String>);

/// An amount being set by moving the mouse.
struct Drag {
    tool: Tool,
    /// Where the mouse was when it began to count: over the picture, not on the tool's button.
    from: Option<Vec2>,
    /// The last place on the shape that was pointed at.
    at: Option<Vec3>,
    axis: Option<usize>,
    before: Saved,
    chosen: BTreeSet<usize>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Extrude,
    Inset,
    Bevel,
    Move,
    Turn,
    Scale,
    Cut,
}

impl Tool {
    const ALL: [(Tool, &'static str, &'static str, &'static str); 7] = [
        (Tool::Extrude, "Extrude", "E", "Pull the chosen faces out, or push them in"),
        (Tool::Inset, "Inset", "I", "A smaller copy of each face inside itself"),
        (Tool::Bevel, "Round edges", "B", "Bevel every sharp edge of the whole shape"),
        (Tool::Move, "Move", "G", "Move the chosen faces. X, Y or Z keeps to one direction"),
        (Tool::Turn, "Turn", "R", "Turn the chosen faces around their middle"),
        (Tool::Scale, "Scale", "S", "Resize the chosen faces around their middle"),
        (Tool::Cut, "Cut", "C", "Cut the shape straight through where you point, making new edges. X, Y or Z chooses the direction"),
    ];
}

pub struct Modeler {
    pub name: String,
    path: PathBuf,
    base: String,
    steps: Vec<String>,
    /// What follows `b:geo()`.
    finish: String,
    poly: Option<Poly>,
    pub chosen: BTreeSet<usize>,
    hover: Option<usize>,
    drag: Option<Drag>,
    undo: Vec<Saved>,
    redo: Vec<Saved>,
    disk: String,
    stale: bool,
    error: Option<String>,
    paint: String,
    /// Where the camera was in the scene.
    from: Transform,
}

#[derive(Component)]
pub struct Marked;

/// A first shape, standing on the ground.
pub fn starter() -> String {
    text("poly.box(1, 1, 1)", &[":select(\"all\"):move(vec3(0, 0.5, 0))".into(), ":mat(\"#9aa3ad rough=0.55\")".into()], "")
}

pub fn is_ours(src: &str) -> bool {
    src.starts_with(HEAD)
}

fn text(base: &str, steps: &[String], finish: &str) -> String {
    let mut s = format!("{HEAD}\nreturn {{ masks = true, build = function(p)\n\tlocal b = {base}\n");
    // A step that is not one of ours is somebody's own code and stays as it is.
    for l in steps { s += &if l.starts_with(':') { format!("\tb{l}\n") } else { format!("\t{l}\n") }; }
    s + &format!("\treturn b:geo(){finish}\nend }}\n")
}

fn parse(src: &str) -> Option<(String, Vec<String>, String)> {
    let mut base = None;
    let mut steps = Vec::new();
    for l in src.lines().map(str::trim) {
        if base.is_none() { base = l.strip_prefix("local b = ").map(String::from); continue; }
        if let Some(f) = l.strip_prefix("return b:geo()") { return Some((base?, steps, f.trim().into())); }
        if l.is_empty() { continue; }
        steps.push(l.strip_prefix('b').filter(|r| r.starts_with(':')).unwrap_or(l).into());
    }
    None
}

/// Where a line has numbers a person may want to change: byte ranges, leaving out lists of faces, which
/// mean nothing on their own.
fn numbers(l: &str) -> Vec<std::ops::Range<usize>> {
    let b = l.as_bytes();
    let skip = l.find("pick({").map(|i| i..l[i..].find("})").map_or(l.len(), |e| i + e));
    let mut out = Vec::new();
    let (mut i, mut quoted) = (0, false);
    while i < b.len() {
        if b[i] == b'"' { quoted = !quoted; }
        let free = !quoted && !skip.as_ref().is_some_and(|s| s.contains(&i));
        let starts = b[i].is_ascii_digit() || (b[i] == b'-' && b.get(i + 1).is_some_and(|c| c.is_ascii_digit()));
        if free && starts && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_')) {
            let s = i;
            i += 1;
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') { i += 1; }
            out.push(s..i);
        } else { i += 1; }
    }
    out
}

fn num(v: f32) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    if r == 0.0 { "0".into() } else { format!("{r}") }
}

/// "Extrude", "Inset"...: the last thing a step does.
fn title(l: &str) -> String {
    let word = l.rsplit(':').find_map(|p| p.split_once('(').map(|x| x.0)).unwrap_or("Code");
    let w = match word { "bevel" => "round edges", "rotate" => "turn", "mat" => "paint", w => w };
    w[..1].to_uppercase() + &w[1..]
}

impl Modeler {
    pub fn open(name: &str, path: PathBuf) -> Result<Modeler, String> {
        let src = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let Some((base, steps, finish)) = parse(&src).filter(|_| is_ours(&src)) else { return Err("This model was written as code. Change it in its file, or ask the assistant".into()) };
        Ok(Modeler { name: name.into(), path, base, steps, finish, poly: None, chosen: BTreeSet::new(), hover: None, drag: None, undo: vec![], redo: vec![], disk: src, stale: true, error: None, paint: "painted_metal".into(), from: default() })
    }
    pub fn source(&self) -> String {
        text(&self.base, &self.steps, &self.finish)
    }
    pub fn dirty(&self) -> bool {
        self.source() != self.disk
    }
    pub fn save(&mut self) -> Result<(), String> {
        let s = self.source();
        std::fs::write(&self.path, &s).map_err(|e| format!("Could not save: {e}"))?;
        self.disk = s;
        Ok(())
    }
    /// Takes over what an AI or another editor wrote to the file, unless that would lose work.
    pub fn reread(&mut self) {
        let Ok(s) = std::fs::read_to_string(&self.path) else { return };
        if s == self.disk || self.dirty() { return; }
        if let Some((b, st, f)) = parse(&s) { self.remember(); (self.base, self.steps, self.finish) = (b, st, f); self.disk = s; self.stale = true; }
    }
    fn state(&self) -> Saved {
        (self.base.clone(), self.steps.clone())
    }
    fn remember(&mut self) {
        self.undo.push(self.state());
        self.redo.clear();
    }
    pub fn undo(&mut self, forward: bool) {
        self.drag = None;
        let Some(p) = (if forward { self.redo.pop() } else { self.undo.pop() }) else { return };
        let now = self.state();
        if forward { self.undo.push(now) } else { self.redo.push(now) }
        (self.base, self.steps) = p;
        self.chosen.clear();
        self.stale = true;
    }
    /// The start of a step: which faces it is about.
    fn pick(&self) -> String {
        let Some(p) = &self.poly else { return String::new() };
        if self.chosen.len() == p.faces.len() { return ":select(\"all\")".into(); }
        if p.selected().into_iter().collect::<BTreeSet<_>>() == self.chosen { return String::new(); }
        format!(":pick({{ {} }})", self.chosen.iter().map(|f| (f + 1).to_string()).collect::<Vec<_>>().join(", "))
    }
    fn line(&self, tool: Tool, v: f32, w: f32, axis: Option<usize>) -> String {
        let along = |a: f32| { let mut p = [0.0; 3]; p[axis.unwrap_or(1)] = a; format!("vec3({}, {}, {})", num(p[0]), num(p[1]), num(p[2])) };
        match tool {
            Tool::Extrude => format!("{}:extrude({})", self.pick(), num(v)),
            Tool::Inset => format!("{}:inset({})", self.pick(), num(v.abs().max(0.001))),
            Tool::Bevel => format!(":select(\"all\"):bevel({}, {{ segs = 2 }})", num(v.abs().max(0.002))),
            Tool::Move => format!("{}:move({})", self.pick(), along(if axis.is_none() { w } else { v })),
            Tool::Turn => format!("{}:rotate({})", self.pick(), along(v * 90.0)),
            Tool::Scale => { let k = (1.0 + v).max(0.01); let mut p = [1.0; 3]; match axis { Some(a) => p[a] = k, None => p = [k; 3] } format!("{}:scale(vec3({}, {}, {}))", self.pick(), num(p[0]), num(p[1]), num(p[2])) }
            Tool::Cut => format!(":cut({}, {})", { let mut p = [0; 3]; p[axis.unwrap_or(1)] = 1; format!("vec3({}, {}, {})", p[0], p[1], p[2]) }, num(v)),
        }
    }
    pub fn start(&mut self, tool: Tool) {
        if self.drag.is_some() || self.poly.is_none() { return; }
        if self.chosen.is_empty() && !matches!(tool, Tool::Bevel | Tool::Cut) { self.error = Some("Click one or more faces first".into()); return; }
        self.error = None;
        let before = self.state();
        let first = match tool { Tool::Cut => middle(self.poly.as_ref()), _ => 0.0 };
        let l = self.line(tool, first, 0.0, None);
        self.steps.push(l);
        self.drag = Some(Drag { tool, from: None, at: None, axis: None, before, chosen: self.chosen.clone() });
        self.stale = true;
    }
    fn finish(&mut self, keep: bool) {
        let Some(d) = self.drag.take() else { return };
        self.stale = true;
        if keep { self.undo.push(d.before); self.redo.clear(); } else { (self.base, self.steps) = d.before; self.chosen = d.chosen; }
    }
    pub fn paint(&mut self, mat: &str) {
        if self.chosen.is_empty() { self.error = Some("Click one or more faces first".into()); return; }
        self.remember();
        let l = format!("{}:mat({})", self.pick(), edits::quote(mat));
        self.steps.push(l);
        self.stale = true;
    }
    fn once(&mut self, code: &str) {
        self.remember();
        let l = format!("{}{code}", self.pick());
        self.steps.push(l);
        self.stale = true;
    }
    /// What an AI is told about the open model.
    pub fn context(&self) -> String {
        let p = self.poly.as_ref();
        let faces: Vec<String> = self.chosen.iter().take(12).filter_map(|f| { let p = p?; if *f >= p.faces.len() { return None; } let (c, n) = (p.center(*f), p.normal(*f)); Some(format!("{} (middle {:.2}, {:.2}, {:.2}, facing {:.1}, {:.1}, {:.1})", f + 1, c.x, c.y, c.z, n.x, n.y, n.z)) }).collect();
        format!("modelling view: models/{}.luau, {} faces, chosen faces: {}\n{}", self.name, p.map_or(0, |p| p.faces.len()), if faces.is_empty() { "none".into() } else { faces.join("; ") }, if self.dirty() { format!("not saved yet, the present steps are:\n{}", self.source()) } else { String::new() })
    }
}

/// Clears the stage for a model: only it and a measuring floor.
pub fn stage(world: &mut World) {
    let _ = super::exec(world, "for _, e in world.all() do e.visible = false end world.env({ sky = \"painted\", top = \"#39424e\", horizon = \"#6a737e\", ground = \"#30343a\", clouds = 0, sunElevation = 48, sunAzimuth = 110, sun = 0.9, fog = 0, bloom = 0.05, exposure = 0.1, ambient = 2.6, vignette = 0, grain = 0, chroma = 0 }) world.spawn({ name = \"__floor\", model = geo.plane(12, 12), material = \"prototype\", pos = vec3(0, -0.002, 0) }) return nil");
    let from = world.query_filtered::<&Transform, With<MainCamera>>().single(world).copied().unwrap_or_default();
    let mut s = world.resource_mut::<Studio>();
    if let Some(m) = &mut s.modeler { m.from = from; }
    s.frame = Some((vec3(0.0, 0.5, 0.0), 1.1));
}

fn ray(world: &mut World) -> Option<Ray3d> {
    let p = world.query_filtered::<&Window, With<PrimaryWindow>>().single(world).ok()?.cursor_position()?;
    super::ray(world, p)
}

/// The height of the middle of a shape.
fn middle(p: Option<&Poly>) -> f32 {
    let Some(p) = p.filter(|p| !p.pos.is_empty()) else { return 0.0 };
    let (lo, hi) = p.pos.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
    (lo + hi) * 0.5
}

/// The face under a ray, and where it is met.
fn hit(p: &Poly, r: Ray3d) -> Option<(usize, Vec3)> {
    let mut best: Option<(f32, usize)> = None;
    for (i, f) in p.faces.iter().enumerate() {
        for k in 1..f.v.len() - 1 {
            let (a, b, c) = (p.pos[f.v[0] as usize], p.pos[f.v[k] as usize], p.pos[f.v[k + 1] as usize]);
            let (e1, e2) = (b - a, c - a);
            let h = r.direction.cross(e2);
            let det = e1.dot(h);
            // Only faces turned toward the viewer.
            if det < 1e-9 { continue; }
            let q = r.origin - a;
            let (u, x) = (q.dot(h) / det, q.cross(e1));
            let v = r.direction.dot(x) / det;
            let t = e2.dot(x) / det;
            if u >= -1e-4 && v >= -1e-4 && u + v <= 1.0001 && t > 0.0 && best.is_none_or(|b| t < b.0) { best = Some((t, i)); }
        }
    }
    best.map(|b| (b.1, r.origin + r.direction * b.0))
}

/// Rebuilds, follows the mouse, and answers clicks and keys.
pub fn run(world: &mut World) {
    if world.resource::<Studio>().modeler.is_none() { return; }
    let r = ray(world);
    let mouse = world.resource::<ButtonInput<MouseButton>>().clone();
    let keys = world.resource::<super::RealInput>().keys.clone();
    let cursor = world.resource::<super::RealInput>().cursor.unwrap_or_default();
    let cam = world.query_filtered::<&Transform, With<MainCamera>>().single(world).copied().unwrap_or_default();
    let mut s = world.resource_mut::<Studio>();
    let (over, reach, busy) = (s.over_view, s.pivot_dist, s.typing || s.blocked);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight, KeyCode::SuperLeft, KeyCode::SuperRight]);
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    let looking = mouse.pressed(MouseButton::Right);
    let m = s.modeler.as_mut().unwrap();
    m.hover = if over && m.drag.is_none() { r.zip(m.poly.as_ref()).and_then(|(r, p)| hit(p, r)).map(|h| h.0) } else { None };
    if let Some(d) = &mut m.drag {
        for (k, a) in [(KeyCode::KeyX, 0), (KeyCode::KeyY, 1), (KeyCode::KeyZ, 2)] { if keys.just_pressed(k) { d.axis = if d.axis == Some(a) { None } else { Some(a) }; } }
        if over && d.from.is_none() { d.from = Some(cursor); }
        if over && let Some(p) = r.zip(m.poly.as_ref()).and_then(|(r, p)| hit(p, r)) { d.at = Some(p.1); }
        let go = (cursor - d.from.unwrap_or(cursor)) * reach * 0.0016;
        // To the right and up is more.
        let mut v = go.x - go.y;
        if ctrl { v = (v * 20.0).round() / 20.0; }
        let (tool, axis) = (d.tool, d.axis);
        // A cut goes where one points.
        let place = d.at.map(|p| p[axis.unwrap_or(1)]);
        if tool == Tool::Cut { v = match place { Some(p) if ctrl => (p * 20.0).round() / 20.0, Some(p) => p, None => middle(m.poly.as_ref()) }; }
        // The step is written against the shape before it, so the faces must be those of before too.
        let now = std::mem::replace(&mut m.chosen, m.drag.as_ref().unwrap().chosen.clone());
        let last = m.steps.pop().unwrap_or_default();
        let head = last.rfind(':').map_or(0, |i| i);
        let mut l = m.line(tool, v, -go.y, axis);
        if tool == Tool::Move && axis.is_none() {
            // Freely in the plane of the picture.
            let w = cam.rotation * vec3(go.x, -go.y, 0.0);
            l = format!(":move(vec3({}, {}, {}))", num(w.x), num(w.y), num(w.z));
        }
        // Keep the choice of faces written when the tool was started.
        let l = if matches!(tool, Tool::Bevel | Tool::Cut) { l } else { format!("{}{}", &last[..head], &l[l.rfind(':').unwrap_or(0)..]) };
        m.chosen = now;
        if l != last { m.stale = true; }
        m.steps.push(l);
        if keys.just_pressed(KeyCode::Enter) || (over && mouse.just_pressed(MouseButton::Left)) { m.finish(true); }
        else if keys.just_pressed(KeyCode::Escape) || mouse.just_pressed(MouseButton::Right) { m.finish(false); }
    } else if !busy && !looking {
        if over && !alt && mouse.just_pressed(MouseButton::Left) {
            match m.hover {
                Some(f) if shift => { if !m.chosen.remove(&f) { m.chosen.insert(f); } }
                Some(f) => m.chosen = BTreeSet::from([f]),
                None if !shift => m.chosen.clear(),
                None => {}
            }
        }
        if !ctrl {
            for (t, _, k, _) in Tool::ALL {
                let code = match k { "E" => KeyCode::KeyE, "I" => KeyCode::KeyI, "B" => KeyCode::KeyB, "G" => KeyCode::KeyG, "R" => KeyCode::KeyR, "S" => KeyCode::KeyS, _ => KeyCode::KeyC };
                if keys.just_pressed(code) { m.start(t); }
            }
            if (keys.just_pressed(KeyCode::Delete) || keys.just_pressed(KeyCode::KeyX)) && !m.chosen.is_empty() { m.once(":delete()"); m.chosen.clear(); }
            if keys.just_pressed(KeyCode::KeyA) { let n = m.poly.as_ref().map_or(0, |p| p.faces.len()); m.chosen = if m.chosen.len() == n { BTreeSet::new() } else { (0..n).collect() }; }
        }
    }
    if std::mem::take(&mut world.resource_mut::<Studio>().modeler.as_mut().unwrap().stale) { build(world); }
    show(world);
}

fn build(world: &mut World) {
    let (code, quick) = { let m = world.resource::<Studio>().modeler.as_ref().unwrap(); (format!("local b = {}\n{}\nlocal old = world.find(\"__model\") if old then old:destroy() end\nworld.spawn({{ name = \"__model\", model = b:geo(){}{} }})\nreturn b", m.base, m.steps.iter().map(|l| if l.starts_with(':') { format!("b{l}") } else { l.clone() }).collect::<Vec<_>>().join("\n"), m.finish, if m.drag.is_some() { "" } else { ":masks()" }), m.drag.is_some()) };
    let Some(vm) = world.get_non_send::<script::Vm>() else { return };
    let lua = vm.lua.clone();
    let r = lua.load(&code).set_name("=model").into_function().and_then(|f| script::limited(Duration::from_secs(10), || script::enter(world, || f.call::<mlua::AnyUserData>(())))).and_then(|u| Ok(u.borrow::<P>()?.0.clone()));
    let mut s = world.resource_mut::<Studio>();
    let m = s.modeler.as_mut().unwrap();
    match r {
        Ok(p) => {
            // An operation leaves its result chosen: the end of an extrusion, the middle of an inset.
            if quick || m.poly.as_ref().is_none_or(|o| o.faces.len() != p.faces.len()) { m.chosen = p.selected().into_iter().filter(|_| p.selected().len() < p.faces.len()).collect(); }
            // Rounding and cutting change every face, so there is nothing to keep chosen.
            if m.steps.last().is_some_and(|l| l.starts_with(":select(\"all\"):bevel") || l.starts_with(":cut(") || l.starts_with(":subdivide(")) { m.chosen.clear(); }
            m.chosen.retain(|f| *f < p.faces.len());
            m.poly = Some(p);
            m.error = None;
        }
        Err(e) => m.error = Some(script::opts::plain(&e)),
    }
}

/// The chosen faces as a tinted skin over the model.
fn show(world: &mut World) {
    let s = world.resource::<Studio>();
    let m = s.modeler.as_ref().unwrap();
    let Some(p) = &m.poly else { return };
    let (mut pos, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    let mut add = |f: usize, c: [f32; 4]| {
        let n = p.normal(f) * 0.0015;
        let b = pos.len() as u32;
        for v in &p.faces[f].v { pos.push((p.pos[*v as usize] + n).to_array()); col.push(c); }
        for k in 1..p.faces[f].v.len() as u32 - 1 { idx.extend([b, b + k, b + k + 1]); }
    };
    for f in &m.chosen { add(*f, [1.0, 0.36, 0.06, 0.55]); }
    if let Some(h) = m.hover.filter(|h| *h < p.faces.len()) { add(h, [1.0, 0.9, 0.8, 0.18]); }
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos.clone()).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; pos.len()]).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col).with_inserted_indices(Indices::U32(idx));
    let old = world.query_filtered::<(Entity, &Mesh3d), With<Marked>>().iter(world).next().map(|(e, h)| (e, h.0.clone()));
    match old {
        Some((e, h)) => {
            world.entity_mut(e).insert(if pos.is_empty() { Visibility::Hidden } else { Visibility::Inherited });
            if !pos.is_empty() { let _ = world.resource_mut::<Assets<Mesh>>().insert(&h, mesh); }
        }
        None if !pos.is_empty() => {
            let h = world.resource_mut::<Assets<Mesh>>().add(mesh);
            let mat = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial { unlit: true, alpha_mode: AlphaMode::Blend, cull_mode: None, depth_bias: 40.0, fog_enabled: false, ..default() });
            world.spawn((Marked, Mesh3d(h), MeshMaterial3d(mat), bevy::camera::visibility::NoFrustumCulling, bevy::light::NotShadowCaster));
        }
        None => {}
    }
}

/// The edges of every face, so that one can see what there is to choose.
pub fn lines(s: Res<Studio>, mut g: Gizmos) {
    let Some(m) = &s.modeler else { return };
    let Some(p) = &m.poly else { return };
    for (i, f) in p.faces.iter().enumerate() {
        let on = m.chosen.contains(&i);
        let n = p.normal(i) * 0.002;
        for k in 0..f.v.len() {
            let (a, b) = (p.pos[f.v[k] as usize] + n, p.pos[f.v[(k + 1) % f.v.len()] as usize] + n);
            g.line(a, b, if on { Color::srgb(1.0, 0.55, 0.2) } else { Color::srgba(0.02, 0.03, 0.05, 0.9) });
        }
    }
}

pub fn leave(world: &mut World) {
    let old: Vec<Entity> = world.query_filtered::<Entity, With<Marked>>().iter(world).collect();
    for e in old { world.despawn(e); }
    if let Some(m) = world.resource_mut::<Studio>().modeler.take() && let Ok(mut t) = world.query_filtered::<&mut Transform, With<MainCamera>>().single_mut(world) { *t = m.from; }
}

pub fn left(s: &mut Studio, ui: &mut egui::Ui) {
    let Some(m) = &mut s.modeler else { return };
    ui.add_space(4.0);
    theme::title(ui, "Steps");
    ui.label(RichText::new("What the model is made of, from first to last. Every number can be changed.").color(theme::DIM).small());
    let mut change: Option<(usize, String)> = None;
    let mut gone = None;
    // While an amount is being set with the mouse, the list only shows it.
    let free = m.drag.is_none();
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| ui.add_enabled_ui(free, |ui| {
        for i in 0..=m.steps.len() {
            let l = if i == 0 { m.base.clone() } else { m.steps[i - 1].clone() };
            let name = if i == 0 { match () { _ if l.starts_with("poly.box") => "Box", _ if l.starts_with("poly.cylinder") => "Cylinder", _ if l.starts_with("poly.grid") => "Sheet", _ => "Shape" }.to_string() } else { title(&l) };
            let faces = l.find("pick({").map(|a| l[a..].split("})").next().unwrap_or("").matches(',').count() + 1);
            egui::Frame::NONE.fill(theme::BG).corner_radius(6).inner_margin(6).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(name).strong());
                    if let Some(n) = faces { ui.label(RichText::new(format!("{n} face{}", if n == 1 { "" } else { "s" })).color(theme::DIM).small()); }
                    if let Some(mat) = l.split(":mat(\"").nth(1).and_then(|r| r.split('"').next()) { ui.label(RichText::new(mat).color(theme::DIM).small()); }
                    if i > 0 { ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| if ui.small_button("x").on_hover_text("Take this step out").clicked() { gone = Some(i - 1); }); }
                });
                let at = numbers(&l);
                if !at.is_empty() {
                    ui.horizontal_wrapped(|ui| for r in at {
                        let was: f32 = l[r.clone()].parse().unwrap_or(0.0);
                        let mut v = was;
                        let whole = l[..r.start].trim_end().ends_with('=');
                        let d = egui::DragValue::new(&mut v).speed(if whole { 0.05 } else { 0.01 }).max_decimals(if whole { 0 } else { 3 });
                        if ui.add(d).changed() && v != was { change = Some((i, format!("{}{}{}", &l[..r.start], num(v), &l[r.end..]))); }
                    });
                }
            });
        }
    }));
    if let Some((i, l)) = change {
        // One undo for a whole drag of a number.
        if ui.input(|i| i.pointer.any_pressed()) || m.undo.is_empty() || m.undo.last().is_some_and(|u| u.1.len() != m.steps.len()) { m.remember(); }
        if i == 0 { m.base = l } else { m.steps[i - 1] = l }
        m.stale = true;
    }
    if let Some(i) = gone { m.remember(); m.steps.remove(i); m.chosen.clear(); m.stale = true; }
}

pub fn right(s: &mut Studio, ui: &mut egui::Ui) {
    let mats: Vec<String> = s.assets.items.iter().filter(|i| i.kind == "materials").map(|i| i.name.clone()).collect();
    let Some(m) = &mut s.modeler else { return };
    ui.add_space(4.0);
    theme::title(ui, "Tools");
    ui.label(RichText::new("Click faces (Shift adds more), choose a tool, move the mouse, click to finish.").color(theme::DIM).small());
    let w = (ui.available_width() - 8.0) / 2.0;
    egui::Grid::new("tools").spacing(size(6.0, 6.0)).show(ui, |ui| for (i, (t, name, key, about)) in Tool::ALL.into_iter().enumerate() {
        if ui.add_enabled(m.drag.is_none(), egui::Button::new(name).right_text(RichText::new(key).color(theme::DIM).small()).min_size(size(w, 28.0))).on_hover_text(about).clicked() { m.start(t); }
        if i % 2 == 1 { ui.end_row(); }
    });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        let n = m.poly.as_ref().map_or(0, |p| p.faces.len());
        if ui.button("All").on_hover_text("A").clicked() { m.chosen = (0..n).collect(); }
        if ui.button("None").clicked() { m.chosen.clear(); }
        if ui.button("Same direction").clicked() && let (Some(p), Some(f)) = (&m.poly, m.chosen.first().copied()) { let d = p.normal(f); m.chosen = (0..n).filter(|i| p.normal(*i).dot(d) > 0.97).collect(); }
        if ui.add_enabled(!m.chosen.is_empty(), egui::Button::new("Delete")).on_hover_text("X").clicked() { m.once(":delete()"); m.chosen.clear(); }
        if ui.add_enabled(m.chosen.len() == 2, egui::Button::new("Connect")).on_hover_text("Join two faces with a tunnel or a bar").clicked() { m.once(":bridge()"); m.chosen.clear(); }
        if ui.button("Smooth").on_hover_text("Rounds the whole shape by dividing it").clicked() { m.remember(); m.steps.push(":subdivide(1)".into()); m.chosen.clear(); m.stale = true; }
    });
    theme::title(ui, "Material");
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("paint").width(w).selected_text(m.paint.clone()).show_ui(ui, |ui| for x in &mats { ui.selectable_value(&mut m.paint, x.clone(), x); });
        if ui.add_enabled(!m.chosen.is_empty(), egui::Button::new("Paint")).clicked() { let p = m.paint.clone(); m.paint(&p); }
    });
    ui.horizontal(|ui| {
        ui.label(RichText::new("or a colour").color(theme::DIM));
        let mut c = egui::Color32::from_hex(m.paint.split(' ').next().unwrap_or("")).map_or([200, 120, 50], |c| [c.r(), c.g(), c.b()]);
        if ui.color_edit_button_srgb(&mut c).changed() { m.paint = format!("#{:02x}{:02x}{:02x} rough=0.55", c[0], c[1], c[2]); }
    });
    theme::title(ui, "Start again from");
    ui.horizontal(|ui| for (n, b) in [("Box", "poly.box(1, 1, 1)"), ("Cylinder", "poly.cylinder(0.5, 1, { sides = 16 })"), ("Sheet", "poly.grid(2, 2, 4, 4)")] {
        if ui.button(n).clicked() { m.remember(); m.base = b.into(); m.steps = vec![format!(":select(\"all\"):move(vec3(0, {}, 0))", if n == "Sheet" { "0" } else { "0.5" }), ":mat(\"#9aa3ad rough=0.55\")".into()]; m.chosen.clear(); m.poly = None; m.stale = true; }
    });
    ui.add_space(6.0);
    if let Some(p) = &m.poly { ui.label(RichText::new(format!("{} faces, {} chosen", p.faces.len(), m.chosen.len())).color(theme::DIM).small()); }
    if let Some(e) = &m.error { ui.label(RichText::new(e).color(theme::BAD)); }
}

/// Words over the picture while an amount is being set.
pub fn hint(s: &Studio) -> String {
    let Some(m) = &s.modeler else { return String::new() };
    match &m.drag {
        Some(d) => {
            let l = m.steps.last().cloned().unwrap_or_default();
            let call = l.rfind(':').map_or("", |i| &l[i + 1..]);
            format!("{call}     {}, click to finish, Esc to cancel{}{}", if d.tool == Tool::Cut { "point at the shape" } else { "move the mouse" }, if matches!(d.tool, Tool::Extrude | Tool::Inset | Tool::Bevel) { "" } else { ", X Y Z for one direction" }, ", Ctrl for steps")
        }
        None => "Click faces     Shift adds     E extrude   I inset   B round edges   G move   R turn   S scale   C cut   X delete   A all     Right mouse turns, middle slides, wheel zooms".into(),
    }
}

pub fn bar(s: &mut Studio, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
    let Some(m) = &mut s.modeler else { return };
    ui.label(RichText::new(format!("models/{}", m.name)).strong().color(egui::Color32::WHITE));
    ui.separator();
    if ui.add_enabled(!m.undo.is_empty(), egui::Button::new("Undo")).on_hover_text("Ctrl+Z").clicked() { m.undo(false); }
    if ui.add_enabled(!m.redo.is_empty(), egui::Button::new("Redo")).on_hover_text("Ctrl+Shift+Z").clicked() { m.undo(true); }
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if theme::primary(ui, "Done", m.drag.is_none()) { acts.push(Act::Shaped(true)); }
        if ui.button(if m.dirty() { "Leave without saving" } else { "Close" }).clicked() { acts.push(Act::Shaped(false)); }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_survive_the_file() {
        let src = starter();
        let (b, st, f) = parse(&src).unwrap();
        assert_eq!(text(&b, &st, &f), src);
        assert!(is_ours(&src) && st.len() == 2);
        // Somebody's own line stays where it was.
        let mixed = src.replace("\treturn b", "\tfor i = 1, 3 do b:grow() end\n\treturn b");
        let (b, st, f) = parse(&mixed).unwrap();
        assert_eq!(st[2], "for i = 1, 3 do b:grow() end");
        assert_eq!(text(&b, &st, &f), mixed);
    }

    #[test]
    fn only_meaningful_numbers_are_offered() {
        let l = ":pick({ 1, 12 }):extrude(-0.25, { scale = 0.5 }):mat(\"#112233 rough=0.4\")";
        assert_eq!(numbers(l).into_iter().map(|r| &l[r]).collect::<Vec<_>>(), ["-0.25", "0.5"]);
        assert_eq!(title(l), "Paint");
        assert_eq!(numbers("vec3(0, 1.5, 0)").len(), 3);
    }
}
