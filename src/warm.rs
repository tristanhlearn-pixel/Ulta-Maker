//! Makes everything a game may show before play starts, behind a loading screen, so that nothing has to be
//! built or compiled in the middle of a fight. What a game uses is found by reading its files: every
//! text in quotes that is the name of an effect, a model, a material and so on.
use crate::script::{self, Game, Running};
use bevy::prelude::*;
use bevy::render::{Render, RenderApp, RenderSystems, render_resource::PipelineCache};
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// Shader programs known to the renderer, and those of them not ready yet.
pub static KNOWN: AtomicUsize = AtomicUsize::new(0);
pub static WAITING: AtomicUsize = AtomicUsize::new(0);

pub fn plugin(app: &mut App) {
    if let Some(r) = app.get_sub_app_mut(RenderApp) {
        r.add_systems(Render, count.in_set(RenderSystems::Cleanup));
    }
}

/// What the shader programs are for, kept only while somebody wants to know.
pub static NAMES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// How a shader program differs from the one most like it.
fn change(old: &[String], new: &str) -> String {
    let parts = |s: &str| -> HashSet<String> { s.split("), ").map(String::from).collect() };
    let label = new.split(' ').next().unwrap_or("");
    let n = parts(new);
    let Some(best) = old.iter().filter(|o| o.starts_with(label)).map(|o| parts(o)).min_by_key(|o| o.symmetric_difference(&n).count()) else { return format!("{label}, the first of its kind") };
    format!("{label}: now {:?}, was {:?}", n.difference(&best).collect::<Vec<_>>(), best.difference(&n).collect::<Vec<_>>())
}

fn count(c: Res<PipelineCache>) {
    let n = c.pipelines().count();
    WAITING.store(c.waiting_pipelines().count(), Relaxed);
    if n > KNOWN.swap(n, Relaxed) && (cfg!(test) || std::env::var_os("ULTRA_TIMING").is_some()) {
        use bevy::render::render_resource::PipelineDescriptor as D;
        let mut l = NAMES.lock().unwrap();
        let first = l.len();
        for p in c.pipelines().skip(l.len()).collect::<Vec<_>>() {
            let name = match &p.descriptor {
                D::RenderPipelineDescriptor(d) => format!("{} {:?} {:?} {:?} {:?}", d.label.as_deref().unwrap_or("?"), d.vertex.shader.id(), d.vertex.shader_defs, d.fragment.as_ref().map(|f| (f.shader.id(), f.targets.iter().flatten().map(|t| t.format).collect::<Vec<_>>())), d.multisample.count),
                D::ComputePipelineDescriptor(d) => format!("compute {} {:?} {:?}", d.label.as_deref().unwrap_or("?"), d.shader.id(), d.entry_point),
                _ => "mesh".into(),
            };
            if std::env::var_os("ULTRA_TIMING").is_some() && first > 0 { eprintln!("  new: {}", change(&l, &name)); }
            l.push(name);
        }
    }
}

const KINDS: [&str; 7] = ["models", "prefabs", "materials", "fx", "post", "sounds", "feel"];

/// Texts in quotes, without understanding the code around them.
fn quoted(src: &str, out: &mut HashSet<String>) {
    for q in ['"', '\''] {
        for l in src.lines() {
            let mut p = l.split(q);
            p.next();
            while let (Some(s), Some(_)) = (p.next(), p.next()) { if !s.is_empty() && s.len() < 64 { out.insert(s.into()); } }
        }
    }
    // Names are also written as fields: tracks = { sound = kick }, or as `[[...]]`, which never names an asset.
}

/// Everything the current game names, and what that names in turn.
pub fn names(w: &World) -> Vec<(&'static str, String)> {
    let Some(g) = w.get_resource::<Game>() else { return vec![] };
    let have: Vec<(&'static str, HashSet<String>)> = KINDS.iter().map(|k| (*k, script::list(w, k).into_iter().collect())).collect();
    let mut texts = HashSet::new();
    let mut files = Vec::new();
    crate::agent::tree(&g.dir, &g.dir, &mut files);
    for f in files.iter().filter(|f| f.ends_with(".luau") && !f.starts_with("tests/")) { quoted(&std::fs::read_to_string(g.dir.join(f)).unwrap_or_default(), &mut texts); }
    let lib = script::library(&w.resource::<crate::app::Root>().0);
    let (mut out, mut seen) = (Vec::new(), HashSet::new());
    let mut todo: Vec<String> = texts.iter().cloned().collect();
    while let Some(t) = todo.pop() {
        for (k, set) in &have {
            if !set.contains(&t) || !seen.insert((*k, t.clone())) { continue; }
            out.push((*k, t.clone()));
            // What the library's own files lean on is not in the game's.
            let mut more = HashSet::new();
            quoted(&std::fs::read_to_string(lib.join(k).join(format!("{t}.luau"))).unwrap_or_default(), &mut more);
            todo.extend(more.into_iter().filter(|m| !texts.contains(m)));
        }
    }
    let rank = |k: &str| KINDS.iter().position(|x| *x == k);
    out.sort_by(|a, b| (rank(a.0), &a.1).cmp(&(rank(b.0), &b.1)));
    out
}

/// Puts one thing before the camera, where the renderer has to prepare for it.
pub fn make(w: &mut World, kind: &str, id: &str) {
    // A broken asset is reported when the game uses it, not here.
    let _ = script::exec(w, &format!("world._warm({kind:?}, {id:?})"), Duration::from_secs(60));
}

pub fn done(w: &mut World) {
    let _ = script::exec(w, "world._warmed()", Duration::from_secs(10));
}

#[derive(PartialEq, Clone, Copy)]
enum Stage {
    Idle,
    /// The screen has to be seen before the work begins.
    Show,
    Make,
    Wait,
}

/// The loading screen of a game that runs in a window of its own.
#[derive(Resource)]
pub struct Loader {
    stage: Stage,
    frame: u32,
    title: String,
    /// What to start with: a game and a scene.
    first: Option<(String, Option<String>)>,
    todo: Vec<(&'static str, String)>,
    all: usize,
    /// Scenes that have been prepared already.
    seen: HashSet<String>,
    quiet: u32,
    known: usize,
    began: Instant,
    /// When the number of finished shaders last changed.
    moved: (usize, Instant),
    share: f32,
}

#[derive(Component)]
struct Screen;
#[derive(Component)]
struct Bar;
#[derive(Component)]
struct Words;

impl Loader {
    pub fn new(game: String, scene: Option<String>) -> Self {
        Loader { stage: Stage::Show, frame: 0, title: game.to_uppercase(), first: Some((game, scene)), todo: vec![], all: 0, seen: HashSet::new(), quiet: 0, known: 0, began: Instant::now(), moved: (0, Instant::now()), share: 0.0 }
    }
}

/// Whether a scene asked for by the game waits for the loading screen. One seen before starts at once.
pub fn holds(w: &mut World, scene: &str) -> bool {
    let Some(mut l) = w.get_resource_mut::<Loader>() else { return false };
    if l.stage != Stage::Idle { return true; }
    if l.seen.contains(scene) { return false; }
    l.stage = Stage::Show;
    l.frame = 0;
    l.share = 0.0;
    pause(w, true);
    true
}

fn pause(w: &mut World, on: bool) {
    w.resource_mut::<Running>().0 = !on;
    // The seconds spent loading are not part of the game.
    w.resource_mut::<Time<Real>>().update();
    let mut t = w.resource_mut::<Time<Virtual>>();
    if on { t.pause() } else { t.unpause() }
}

pub fn install(app: &mut App, l: Loader) {
    app.insert_resource(l).add_systems(Last, run);
}

fn screen(w: &mut World, title: &str) {
    w.spawn((Screen, Node { width: percent(100), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, flex_direction: FlexDirection::Column, row_gap: px(16), ..default() }, BackgroundColor(Color::BLACK), GlobalZIndex(i32::MAX))).with_children(|p| {
        p.spawn((Text::new(title), TextFont { font_size: FontSize::Px(44.0), ..default() }, TextColor(Color::srgb(0.9, 0.9, 0.88))));
        p.spawn((Node { width: px(360), height: px(4), ..default() }, BackgroundColor(Color::srgb(0.14, 0.14, 0.15)))).with_children(|p| { p.spawn((Bar, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(Color::srgb(0.9, 0.9, 0.88)))); });
        p.spawn((Words, Text::new("Loading"), TextFont { font_size: FontSize::Px(16.0), ..default() }, TextColor(Color::srgb(0.55, 0.55, 0.53))));
    });
}

fn run(w: &mut World) {
    if w.resource::<Loader>().stage == Stage::Idle {
        // For checking that preparing was complete.
        if std::env::var_os("ULTRA_TIMING").is_some() {
            let n = KNOWN.load(Relaxed);
            let mut l = w.resource_mut::<Loader>();
            if n > l.known { eprintln!("{} shaders prepared during play", n - l.known); l.known = n; }
        }
        return;
    }
    w.resource_scope(|w, mut l: Mut<Loader>| {
        let l = &mut *l;
        l.frame += 1;
        let mut say = None;
        match l.stage {
            Stage::Show => {
                if l.frame == 1 { l.began = Instant::now(); screen(w, &l.title.clone()); }
                // A few frames get the picture onto the screen.
                if l.frame < 5 { return; }
                let r = match l.first.take() {
                    Some((g, s)) => script::load_game(w, &g, s.as_deref()),
                    None => { script::next_scene(w); Ok(()) }
                };
                if let Err(e) = r { crate::logs::push("error", e); }
                if let Ok(t) = script::exec(w, "world._title", Duration::from_secs(1)) && !t.is_empty() && t != "nil" {
                    l.title = t.trim_matches('"').to_uppercase();
                    for mut x in w.query::<&mut Window>().iter_mut(w) { x.title = t.trim_matches('"').into(); }
                }
                l.seen.insert(script::exec(w, "world.scene()", Duration::from_secs(1)).unwrap_or_default().trim_matches('"').into());
                pause(w, true);
                l.todo = names(w);
                l.todo.reverse();
                l.all = l.todo.len().max(1);
                l.stage = Stage::Make;
                say = Some("Building the world".to_string());
            }
            Stage::Make => {
                let t = Instant::now();
                while t.elapsed() < Duration::from_millis(25) && let Some((k, id)) = l.todo.pop() { make(w, k, &id); }
                l.share = l.share.max(0.1 + 0.4 * (1.0 - l.todo.len() as f32 / l.all as f32));
                if l.todo.is_empty() { (l.stage, l.quiet, l.known, l.frame) = (Stage::Wait, 0, 0, 0); l.moved = (0, Instant::now()); }
            }
            Stage::Wait => {
                let (known, waiting) = (KNOWN.load(Relaxed), WAITING.load(Relaxed));
                // New things can still turn up a few frames after the last ones are ready.
                if waiting == 0 && known == l.known { l.quiet += 1 } else { l.quiet = 0 }
                l.known = known;
                if l.moved.0 != known - waiting.min(known) || l.quiet == 0 && waiting == 0 { l.moved = (known - waiting.min(known), Instant::now()); }
                l.share = l.share.max(0.5 + 0.5 * (1.0 - waiting as f32 / known.max(1) as f32));
                if waiting > 0 { say = Some(format!("Preparing graphics, {} of {known}", known - waiting)); }
                if l.quiet == 12 { done(w); }
                // The view without the things made for warming up needs a moment too.
                // A shader that never gets ready, because its code is broken, must not keep anyone from playing.
                if l.quiet >= 20 || l.moved.1.elapsed() > Duration::from_secs(90) || l.began.elapsed() > Duration::from_secs(600) {
                    done(w);
                    if std::env::var_os("ULTRA_TIMING").is_some() { eprintln!("ready after {:.1} s, {known} shaders for {} things", l.began.elapsed().as_secs_f32(), l.all); }
                    l.stage = Stage::Idle;
                    let old: Vec<Entity> = w.query_filtered::<Entity, With<Screen>>().iter(w).collect();
                    for e in old { w.despawn(e); }
                    pause(w, false);
                    return;
                }
            }
            Stage::Idle => {}
        }
        for mut n in w.query_filtered::<&mut Node, With<Bar>>().iter_mut(w) { n.width = percent(l.share * 100.0); }
        if let Some(t) = say { for mut x in w.query_filtered::<&mut Text, With<Words>>().iter_mut(w) { x.0 = t.clone(); } }
    });
}

#[cfg(test)]
mod tests {
    /// Everything a script may show later has been prepared: playing compiles nothing.
    #[test]
    fn nothing_is_compiled_during_play() {
        let d = tempfile::tempdir().unwrap();
        let g = d.path().join("games/t");
        let put = |f: &str, t: &str| { let p = g.join(f); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap(); };
        put("game.luau", "return { title = \"T\", start = \"main\" }");
        put("scenes/main.luau", "return { env = { gi = false, ao = 0, bloom = 0, aa = \"none\" }, build = function(world) world.spawn({ name = \"floor\", model = geo.box(9, 1, 9), pos = vec3(0, -0.5, 0), material = \"#888888\", body = \"static\" }) world.spawn({ name = \"box\", model = geo.box(1, 1, 1), pos = vec3(0, 0.5, 0), material = \"#cc8844\" }) end }");
        put("scripts/later.luau", "return { bang = function(self) world.fx(\"sparks\", { pos = vec3(0, 1, 0) }) self.entity.material = \"lava\" world.spawn(\"crate\", { pos = vec3(2, 0.5, 0) }) end }");
        put("prefabs/crate.luau", "return { model = geo.box(1, 1, 1):masks(), material = \"wood_t\", body = \"static\" }");
        put("materials/wood_t.luau", "return { surface = [[ s.albedo = vec3<f32>(0.4, 0.2, 0.1) * (0.8 + 0.2 * noise3(c.pos * 9.0)); ]] }");
        // A link would need rights on Windows; the library is small enough to copy.
        crate::agent::copy(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("library"), &d.path().join("library")).unwrap();
        let mut e = crate::app::Engine::new(d.path());
        crate::script::load_game(e.world(), "t", None).unwrap();
        let l = super::names(e.world());
        for want in [("fx", "sparks"), ("materials", "lava"), ("prefabs", "crate"), ("materials", "wood_t")] { assert!(l.iter().any(|x| (x.0, x.1.as_str()) == want), "{want:?} not in {l:?}"); }
        for (k, id) in l { super::make(e.world(), k, &id); }
        let size = bevy::math::uvec2(64, 36);
        e.capture(size, 1).unwrap();
        super::done(e.world());
        e.capture(size, 1).unwrap();
        let before = super::KNOWN.load(super::Relaxed);
        crate::script::exec(e.world(), "(function() local b = world.find(\"box\") b:script(\"later\") b:send(\"bang\") end)()", std::time::Duration::from_secs(5)).unwrap();
        for _ in 0..5 { e.frame(1.0 / 60.0); }
        e.capture(size, 1).unwrap();
        let n = super::NAMES.lock().unwrap();
        assert_eq!(super::KNOWN.load(super::Relaxed), before, "compiled during play: {:#?}", &n[before.min(n.len())..]);
        drop(n);
        // Nor does starting the scene over.
        crate::script::exec(e.world(), "world.load(\"main\")", std::time::Duration::from_secs(5)).unwrap();
        for _ in 0..5 { e.frame(1.0 / 60.0); }
        crate::script::exec(e.world(), "(function() local b = world.find(\"box\") b:script(\"later\") b:send(\"bang\") end)()", std::time::Duration::from_secs(5)).unwrap();
        for _ in 0..5 { e.frame(1.0 / 60.0); }
        e.capture(size, 1).unwrap();
        let n = super::NAMES.lock().unwrap();
        assert_eq!(super::KNOWN.load(super::Relaxed), before, "compiled on a restart: {:#?}", &n[before.min(n.len())..]);
    }

    #[test]
    fn names_in_quotes_are_found() {
        let mut s = std::collections::HashSet::new();
        super::quoted("world.fx(\"fire\", { pos = p }) world.spawn('crate')\nlocal x = \"a\" .. \"b/c\"", &mut s);
        for n in ["fire", "crate", "a", "b/c"] { assert!(s.contains(n), "{n}"); }
    }
}
