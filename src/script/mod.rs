//! Embeds Luau (JIT-compiled) and runs games written in it.
pub mod hints;
pub mod assets;
pub mod geo_api;
pub mod opts;
pub mod world_api;

use crate::app::Root;
use bevy::prelude::*;
use mlua::prelude::*;
use opts::*;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

thread_local! {
    static WORLD: Cell<*mut World> = const { Cell::new(std::ptr::null_mut()) };
    static DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
}

struct Restore(*mut World);
impl Drop for Restore {
    fn drop(&mut self) {
        WORLD.set(self.0);
    }
}

/// Lends the world to script code for the duration of `f`.
pub fn enter<R>(world: &mut World, f: impl FnOnce() -> R) -> R {
    let _r = Restore(WORLD.replace(world));
    f()
}

/// Same as [`enter`], for engine functions that were themselves called from a script and need to
/// call back into it.
pub fn reenter<R>(world: &mut World, f: impl FnOnce() -> R) -> R {
    enter(world, f)
}

/// Borrows the world inside a function called from a script. While borrowed, nested calls fail
/// cleanly instead of aliasing it.
pub fn with<R>(f: impl FnOnce(&mut World) -> LuaResult<R>) -> LuaResult<R> {
    let p = WORLD.replace(std::ptr::null_mut());
    let _r = Restore(p);
    if p.is_null() {
        return err("the engine cannot be used here (no game is running, or a function is being called during another engine call)");
    }
    // Sound because `enter` holds the unique borrow for as long as the pointer is set, and it is
    // cleared above for the length of this call.
    f(unsafe { &mut *p })
}

/// Runs with a time limit so a runaway loop cannot freeze the engine.
pub fn limited<R>(limit: Duration, f: impl FnOnce() -> R) -> R {
    let old = DEADLINE.replace(Some(Instant::now() + limit));
    let r = f();
    DEADLINE.set(old);
    r
}

/// The running game's script state.
pub struct Vm {
    pub lua: Lua,
    tick: LuaFunction,
    fixed: LuaFunction,
    contact: LuaFunction,
    anim: LuaFunction,
    menu: LuaFunction,
    pending: LuaFunction,
}

/// The pause menu is open: the game stands still and only the menu listens.
#[derive(Resource, Default)]
pub struct MenuOpen(pub bool);

#[derive(Resource, Clone)]
pub struct Game {
    pub name: String,
    pub dir: PathBuf,
}

/// Marks everything a game created, so it can be cleared on reload.
#[derive(Component)]
pub struct Owned;

/// Whether game time advances.
#[derive(Resource)]
pub struct Running(pub bool);

pub fn plugin(app: &mut App) {
    app.init_resource::<assets::Assets_>().init_resource::<crate::anim::Clips>().insert_resource(Running(true)).init_resource::<MenuOpen>();
    app.add_systems(Update, tick).add_systems(FixedUpdate, fixed);
    app.add_systems(PostUpdate, crate::anim::animate.before(bevy::transform::TransformSystems::Propagate));
    world_api::plugin(app);
}

pub fn library(root: &Path) -> PathBuf {
    root.join("library")
}

/// Resolves `files/...` inside the game (or the shared library) and refuses to leave them.
pub fn game_file(world: &World, p: &str) -> LuaResult<PathBuf> {
    let Some(g) = world.get_resource::<Game>() else { return err("no game is loaded") };
    let rel = Path::new(p);
    if rel.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
        return err(format!("\"{p}\" must be a path inside the game folder, such as \"files/rock.png\""));
    }
    for d in [g.dir.clone(), library(&world.resource::<Root>().0)] {
        if d.join(rel).is_file() {
            return Ok(d.join(rel));
        }
    }
    err(format!("{p} does not exist in {}", g.dir.display()))
}

/// Ids of every definition of one kind, from the game and the library.
pub fn list(world: &World, kind: &str) -> Vec<String> {
    let mut v = Vec::new();
    fn walk(base: &Path, d: &Path, v: &mut Vec<String>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, v);
            } else if p.extension().is_some_and(|x| x == "luau") {
                v.push(p.strip_prefix(base).unwrap().with_extension("").to_string_lossy().replace('\\', "/"));
            }
        }
    }
    if let Some(g) = world.get_resource::<Game>() {
        walk(&g.dir.join(kind), &g.dir.join(kind), &mut v);
    }
    let lib = library(&world.resource::<Root>().0).join(kind);
    walk(&lib, &lib, &mut v);
    // Changes made by hand lie beside what they belong to.
    v.retain(|n| !n.ends_with(".edits"));
    v.sort();
    v.dedup();
    v
}

fn read_chunk(world: &World, rel: &str) -> LuaResult<Option<(String, String)>> {
    let Some(g) = world.get_resource::<Game>() else { return err("no game is loaded") };
    let path = Path::new(rel);
    if path.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
        return err(format!("\"{rel}\" is not a valid name: use plain paths such as \"props/barrel\""));
    }
    for (d, tag) in [(g.dir.clone(), ""), (library(&world.resource::<Root>().0), "library/")] {
        let f = d.join(format!("{rel}.luau"));
        if f.is_file() {
            let s = std::fs::read_to_string(&f).map_err(|e| LuaError::runtime(format!("{rel}.luau: {e}")))?;
            hints::remember(&format!("{tag}{rel}.luau"), &s);
            return Ok(Some((s, format!("={tag}{rel}.luau"))));
        }
    }
    Ok(None)
}

/// The text of a Luau file from the game or the library.
pub fn source(world: &World, rel: &str) -> Option<String> {
    read_chunk(world, rel).ok().flatten().map(|x| x.0)
}

/// Loads and caches `<kind>/<id>.luau`, which must return a table (or, for scenes, a function).
pub fn load_value(world: &mut World, kind: &str, id: &str) -> LuaResult<LuaValue> {
    let lua = world.non_send::<Vm>().lua.clone();
    let cache: LuaTable = lua.named_registry_value("defs")?;
    let key = if kind.is_empty() { id.to_string() } else { format!("{kind}/{id}") };
    let v: LuaValue = cache.get(key.as_str())?;
    if !v.is_nil() {
        return Ok(v);
    }
    let Some((src, name)) = read_chunk(world, &key)? else {
        if kind.is_empty() {
            return err(format!("the game has no {id}.luau"));
        }
        let have = list(world, kind);
        return err(unknown(&format!("there is no {kind}/{id}.luau"), id, have.iter().map(|s| s.as_str())).replace(": unknown", "; looked for"));
    };
    let v: LuaValue = reenter(world, || lua.load(src).set_name(name).eval())?;
    if v.is_nil() {
        return err(format!("{key}.luau must end with `return {{ ... }}`"));
    }
    let v = match v {
        LuaValue::Table(t) if matches!(kind, "materials" | "fx" | "post" | "textures" | "sounds" | "prefabs" | "feel" | "brains" | "talks") => LuaValue::Table(with_base(world, kind, id, t)?),
        v => v,
    };
    cache.set(key.as_str(), v.clone())?;
    Ok(v)
}

pub fn load_def(world: &mut World, kind: &str, id: &str) -> LuaResult<LuaTable> {
    match load_value(world, kind, id)? {
        LuaValue::Table(t) => Ok(t),
        v => err(format!("{kind}/{id}.luau must return a table, but returned {}", describe(&v))),
    }
}

/// `{ base = "lava", uniforms = { speed = 2 } }` is the definition `lava` with some values changed.
pub fn with_base(world: &mut World, kind: &str, id: &str, t: LuaTable) -> LuaResult<LuaTable> {
    thread_local! { static DEPTH: Cell<usize> = const { Cell::new(0) } }
    let base = match t.raw_get::<LuaValue>("base")? { LuaValue::String(b) => b.to_string_lossy(), LuaValue::Nil => return Ok(t), v => return err(format!("{kind}/{id}: base must be the name of another one, got {}", describe(&v))) };
    if DEPTH.get() > 8 { return err(format!("{kind}/{id}: its base leads back to itself")); }
    let have = list(world, kind);
    if !have.contains(&base) { return err(opts::unknown(&format!("{kind}/{id} base"), &base, have.iter().map(|s| s.as_str()))); }
    DEPTH.set(DEPTH.get() + 1);
    let b = load_value(world, kind, &base);
    DEPTH.set(DEPTH.get() - 1);
    let LuaValue::Table(b) = b? else { return err(format!("{kind}/{base} is not a table, so it cannot be a base")) };
    let lua = world.non_send::<Vm>().lua.clone();
    // Copies, because definitions are shared.
    let copy = |t: &LuaTable| -> LuaResult<LuaTable> { let n = lua.create_table()?; for p in t.pairs::<LuaValue, LuaValue>() { let (k, v) = p?; n.raw_set(k, v)?; } Ok(n) };
    let out = copy(&b)?;
    for p in t.pairs::<LuaValue, LuaValue>() {
        let (k, v) = p?;
        let name = k.as_string().map(|s| s.to_string_lossy()).unwrap_or_default();
        if name == "base" { continue; }
        if matches!(name.as_str(), "uniforms" | "params") && let (LuaValue::Table(new), LuaValue::Table(old)) = (&v, out.raw_get::<LuaValue>(k.clone())?) {
            let m = copy(&old)?;
            for p in new.pairs::<LuaValue, LuaValue>() { let (k, v) = p?; m.raw_set(k, v)?; }
            out.raw_set(k, m)?;
        } else { out.raw_set(k, v)?; }
    }
    Ok(out)
}

fn new_vm(world: &mut World) -> LuaResult<Vm> {
    let lua = Lua::new();
    lua.set_compiler(mlua::chunk::Compiler::new().set_optimization_level(2).set_debug_level(1).set_type_info_level(1).set_vector_ctor("vector.create").set_mutable_globals(["world", "input"].map(String::from).to_vec()));
    lua.enable_jit(true);
    lua.set_interrupt(|_| {
        if DEADLINE.get().is_some_and(|d| Instant::now() > d) {
            DEADLINE.set(None);
            return err("script ran too long and was stopped (is there an endless loop?)");
        }
        Ok(mlua::VmState::Continue)
    });
    lua.set_named_registry_value("defs", lua.create_table()?)?;
    let g = lua.globals();
    g.set("print", lua.create_function(|_, a: LuaMultiValue| {
        let s: Vec<String> = a.iter().map(|v| show(v, 0)).collect();
        crate::logs::push("print", s.join(" "));
        Ok(())
    })?)?;
    g.set("require", lua.create_function(|lua, p: String| {
        let cache: LuaTable = lua.named_registry_value("defs")?;
        let key = format!("require:{p}");
        let v: LuaValue = cache.get(key.as_str())?;
        if !v.is_nil() {
            return Ok(v);
        }
        let Some((src, name)) = with(|w| match read_chunk(w, &p)? { Some(x) => Ok(Some(x)), None => read_chunk(w, &format!("lib/{p}")) })? else { return err(format!("require(\"{p}\"): no {p}.luau in the game folder, its lib folder or the library")) };
        let v: LuaValue = lua.load(src).set_name(name).eval()?;
        let v = if v.is_nil() { LuaValue::Boolean(true) } else { v };
        cache.set(key, v.clone())?;
        Ok(v)
    })?)?;
    geo_api::register(&lua)?;
    world_api::register(&lua)?;
    let hooks: LuaTable = enter(world, || lua.load(include_str!("prelude.luau")).set_name("=prelude.luau").eval())?;
    let inner: LuaTable = hooks.get("inner")?;
    for (name, src) in [("menu", include_str!("more/menu.luau")), ("warm", include_str!("more/warm.luau")), ("feel", include_str!("more/feel.luau")), ("story", include_str!("more/story.luau")), ("camera", include_str!("more/camera.luau")), ("brain", include_str!("more/brain.luau")), ("test", include_str!("more/test.luau"))] {
        enter(world, || lua.load(src).set_name(format!("={name}.luau")).call::<()>(inner.clone()))?;
    }
    hints::learn(&lua, &hooks.get("entity")?)?;
    Ok(Vm { tick: hooks.get("tick")?, fixed: hooks.get("fixed")?, contact: hooks.get("contact")?, anim: hooks.get("anim")?, menu: hooks.get("menu")?, pending: hooks.get("pending")?, lua })
}

/// Readable form of any value, for print and tool results.
pub fn show(v: &LuaValue, depth: usize) -> String {
    match v {
        LuaValue::String(s) if depth == 0 => s.to_string_lossy(),
        LuaValue::String(s) => format!("\"{}\"", s.to_string_lossy()),
        LuaValue::Number(n) => trim(*n),
        LuaValue::Vector(p) => format!("vec3({}, {}, {})", trim(p.x() as f64), trim(p.y() as f64), trim(p.z() as f64)),
        LuaValue::Table(t) => {
            if t.metatable().is_some_and(|m| m.contains_key("__tostring").unwrap_or(false)) {
                return v.to_string().unwrap_or_else(|_| "table".into());
            }
            if depth > 4 {
                return "{...}".into();
            }
            let n = t.raw_len();
            let mut out: Vec<String> = (1..=n.min(60)).filter_map(|i| t.raw_get::<LuaValue>(i).ok()).map(|v| show(&v, depth + 1)).collect();
            if n > 60 {
                out.push(format!("... {} more", n - 60));
            }
            for p in t.pairs::<LuaValue, LuaValue>().flatten() {
                if matches!(&p.0, LuaValue::Integer(i) if *i >= 1 && *i as usize <= n) || matches!(&p.0, LuaValue::Number(i) if *i >= 1.0 && *i as usize <= n) {
                    continue;
                }
                if out.len() > 80 {
                    out.push("...".into());
                    break;
                }
                out.push(format!("{} = {}", show(&p.0, 0), show(&p.1, depth + 1)));
            }
            format!("{{{}}}", out.join(", "))
        }
        v => v.to_string().unwrap_or_else(|_| v.type_name().into()),
    }
}

fn trim(n: f64) -> String {
    if n == n.trunc() && n.abs() < 1e15 {
        return format!("{}", n as i64);
    }
    let s = format!("{n:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub fn report(context: &str, e: &LuaError) {
    crate::logs::push("error", if context.is_empty() { plain(e) } else { format!("{context}: {}", plain(e)) });
}

/// Removes everything the current game made.
pub fn unload(world: &mut World) {
    let old: Vec<Entity> = world.query_filtered::<Entity, (With<Owned>, Without<ChildOf>)>().iter(world).collect();
    for e in old {
        if let Ok(e) = world.get_entity_mut(e) {
            e.despawn();
        }
    }
    world.insert_resource(assets::Assets_::default());
    world.insert_resource(crate::anim::Clips::default());
    crate::mat::set_weather(world, false);
    let mut env = world.resource_mut::<crate::env::EnvState>();
    env.env = default();
    env.dirty = true;
    world.remove_non_send::<Vm>();
    if std::mem::take(&mut world.resource_mut::<MenuOpen>().0) { world.resource_mut::<Time<Virtual>>().unpause(); }
    world_api::reset(world);
}

/// Loads `games/<name>` and starts its first scene. Any problem is returned as readable text.
/// Starts a game from its beginning.
pub fn load_game(world: &mut World, name: &str, scene: Option<&str>) -> Result<(), String> {
    let root = world.resource::<Root>().0.clone();
    let dir = root.join("games").join(name);
    let valid = !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || "-_".contains(c));
    if !valid || !dir.is_dir() {
        let mut have: Vec<String> = std::fs::read_dir(root.join("games")).into_iter().flatten().flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into()).collect();
        have.sort();
        return Err(format!("there is no game called \"{name}\". Games: {}", have.join(", ")));
    }
    unload(world);
    world.remove_resource::<world_api::Online>();
    assets::trim_cache(&root);
    world.insert_resource(Game { name: name.into(), dir });
    let vm = new_vm(world).map_err(|e| plain(&e))?;
    let lua = vm.lua.clone();
    world.insert_non_send(vm);
    let start: LuaFunction = lua.named_registry_value("start").map_err(|e| plain(&e))?;
    limited(Duration::from_secs(120), || enter(world, || start.call::<()>(scene))).map_err(|e| plain(&e))
}

/// Runs code in the live game. Returns the value of the last expression or `return`.
pub fn exec(world: &mut World, code: &str, limit: Duration) -> Result<String, String> {
    let Some(vm) = world.get_non_send::<Vm>() else { return Err("no game is loaded".into()) };
    let lua = vm.lua.clone();
    hints::remember("exec", code);
    // Accept a bare expression as well as statements.
    let f = lua.load(format!("return {code}")).set_name("=exec").into_function().or_else(|_| lua.load(code).set_name("=exec").into_function()).map_err(|e| plain(&e))?;
    let r: LuaMultiValue = limited(limit, || enter(world, || f.call(()))).map_err(|e| plain(&e))?;
    Ok(r.iter().map(|v| show(v, 1)).collect::<Vec<_>>().join(", "))
}

/// Nanoseconds spent in scripts, for the performance report.
pub static SPENT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn call(world: &mut World, pick: fn(&Vm) -> &LuaFunction, what: &str, args: impl IntoLuaMulti) {
    let Some(vm) = world.get_non_send::<Vm>() else { return };
    let f = pick(vm).clone();
    let start = Instant::now();
    if let Err(e) = limited(Duration::from_secs(20), || enter(world, || f.call::<()>(args))) {
        report(what, &e);
    }
    SPENT.fetch_add(start.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
}

fn tick(world: &mut World) {
    if !world.resource::<Running>().0 { return; }
    if world.resource::<MenuOpen>().0 {
        call(world, |v| &v.menu, "pause menu", ());
        return turn_scene(world);
    }
    let dt = world.resource::<Time>().delta_secs();
    if dt <= 0.0 { return; }
    for (a, b, start, sensor, speed) in world_api::take_contacts(world) {
        call(world, |v| &v.contact, "contact", (a.to_bits() as f64, b.to_bits() as f64, start, sensor, speed));
    }
    let mut events = Vec::new();
    for (e, mut a) in world.query::<(Entity, &mut crate::anim::Animator)>().iter_mut(world) {
        events.extend(std::mem::take(&mut a.events).into_iter().map(|n| (e, n)));
    }
    for (e, n) in events {
        call(world, |v| &v.anim, "animation event", (e.to_bits() as f64, n));
    }
    call(world, |v| &v.tick, "update", dt);
    turn_scene(world);
}

/// Goes to the scene the game has asked for, if any.
fn turn_scene(world: &mut World) {
    let Some(l) = world.get_non_send::<Vm>().map(|v| v.lua.clone()) else { return };
    let Ok(Some(n)) = l.named_registry_value::<Option<String>>("next scene") else { return };
    if !crate::warm::holds(world, &n) { next_scene(world); }
}

pub fn next_scene(world: &mut World) {
    // A scene asked for during the frame loads now, with time enough to build a large level.
    let next = world.get_non_send::<Vm>().map(|v| v.pending.clone());
    if let Some(f) = next {
        if let Err(e) = limited(Duration::from_secs(600), || enter(world, || f.call::<()>(()))) {
            crate::logs::push("error", plain(&e));
        }
    }
}

pub fn fixed(world: &mut World) {
    if world.resource::<Running>().0 {
        let dt = world.resource::<Time>().delta_secs();
        call(world, |v| &v.fixed, "fixed update", dt);
    }
}
