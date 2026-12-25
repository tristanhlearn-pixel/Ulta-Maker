//! Runs the real engine binary the way an agent does. Needs a Vulkan, Metal or DX12 device; a
//! software one such as lavapipe is enough.
#![recursion_limit = "256"]
use serde_json::{Value, json};
use base64::Engine as _;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Engine(Child, ChildStdin, BufReader<ChildStdout>);

impl Engine {
    fn new(root: &Path) -> Self {
        Self::with(root, "full")
    }
    fn with(root: &Path, limits: &str) -> Self {
        let mut c = Command::new(env!("CARGO_BIN_EXE_ultra")).arg("engine").arg("--root").arg(root).env("ULTRA_MUTE", "1").env("ULTRA_LIMITS", limits).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let (i, o) = (c.stdin.take().unwrap(), BufReader::new(c.stdout.take().unwrap()));
        Engine(c, i, o)
    }
    fn raw(&mut self, op: &str, args: Value) -> Value {
        writeln!(self.1, "{}", json!({"op": op, "args": args})).unwrap();
        let mut l = String::new();
        self.2.read_line(&mut l).unwrap();
        assert!(!l.is_empty(), "the engine exited during {op}");
        serde_json::from_str(&l).unwrap()
    }
    /// Runs an operation that must succeed without logging errors.
    fn ok(&mut self, op: &str, args: Value) -> Value {
        let what = args.to_string();
        let r = self.raw(op, args);
        let t = r["text"].as_str().unwrap();
        assert!(r["error"] == false && !t.contains("ERROR"), "{op} {}\n{t}", what.chars().take(400).collect::<String>());
        r
    }
    fn fails(&mut self, code: &str) -> String {
        let r = self.raw("exec", json!({"code": code}));
        assert_eq!(r["error"], true, "should fail: {code}\n{}", r["text"]);
        r["text"].as_str().unwrap().into()
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn repo() -> PathBuf {
    env!("CARGO_MANIFEST_DIR").into()
}

fn copy(a: &Path, b: &Path) {
    std::fs::create_dir_all(b).unwrap();
    for e in std::fs::read_dir(a).unwrap().flatten() {
        let t = b.join(e.file_name());
        if e.path().is_dir() { copy(&e.path(), &t) } else { std::fs::copy(e.path(), t).unwrap(); }
    }
}

/// A throwaway project with the real library.
fn project(files: &[(String, String)]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    copy(&repo().join("library"), &d.path().join("library"));
    copy(&repo().join("templates"), &d.path().join("templates"));
    for (p, s) in files {
        let f = d.path().join("games/doc").join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, s).unwrap();
    }
    d
}

/// `(page, info string, code)` for every fenced block in the manual.
fn samples() -> Vec<(String, String, String)> {
    let mut v = Vec::new();
    let mut pages: Vec<_> = std::fs::read_dir(repo().join("docs")).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "md")).collect();
    pages.sort();
    for p in pages {
        let s = std::fs::read_to_string(&p).unwrap();
        let mut cur: Option<(String, String)> = None;
        for l in s.lines() {
            match (&mut cur, l.strip_prefix("```")) {
                (None, Some(i)) => cur = Some((i.into(), String::new())),
                (Some(_), Some(_)) => { let (i, c) = cur.take().unwrap(); v.push((p.file_stem().unwrap().to_string_lossy().into(), i, c)); }
                (Some((_, c)), None) => { c.push_str(l); c.push('\n'); }
                _ => {}
            }
        }
    }
    v
}

#[test]
fn every_sample_in_the_manual_works() {
    let s = samples();
    let files: Vec<(String, String)> = s.iter().filter_map(|(_, i, c)| Some((i.strip_prefix("lua file=")?.to_string(), c.clone()))).collect();
    assert!(files.len() > 15);
    let d = project(&files);
    let mut e = Engine::new(d.path());
    e.ok("project", json!({"action": "check", "game": "doc"}));
    for (page, _, code) in s.iter().filter(|(_, i, _)| i == "lua run") {
        let r = e.raw("exec", json!({"code": code, "fresh": true, "run": 0.6}));
        let t = r["text"].as_str().unwrap();
        assert!(r["error"] == false && !t.contains("ERROR"), "sample in {page}.md failed:\n{code}\n{t}");
    }
    // Material and effect shaders only compile when drawn.
    for a in ["fx/sparks_doc", "fx/orbit_doc"] {
        e.ok("look", json!({"asset": a, "frames": 2, "size": [160, 120], "seconds": 0.5}));
    }
    e.ok("look", json!({"asset": "anims/sway_doc", "anim": "worm_doc", "frames": 2, "size": [160, 120]}));
}

#[test]
fn physics_input_and_playtests() {
    let s = samples();
    let files: Vec<(String, String)> = s.iter().filter_map(|(_, i, c)| Some((i.strip_prefix("lua file=")?.to_string(), c.clone()))).collect();
    let d = project(&files);
    let mut e = Engine::new(d.path());
    // Walks forward, jumps, and the crate falls and rests.
    e.ok("play", json!({"game": "doc", "steps": [
        {"wait": 0.5}, {"expect": "world.find('player').grounded"},
        {"hold": "W", "for": 1.0}, {"expect": "world.find('player').pos.z < 2.5"},
        {"hold": ["W", "Shift"], "for": 0.5}, {"tap": "Space"}, {"wait": 0.15}, {"expect": "world.find('player').pos.y > 0.4"},
        {"wait": 1.2}, {"expect": "math.abs(world.find('player').pos.y) < 0.05"},
        {"expect": "math.abs(world.find('crate').pos.y - 0.5) < 0.05"}, {"look": [90, 0], "for": 0.3}, {"expect": "math.abs(world.camera.yaw - 90) < 2"}
    ]}));
    // Values reach the part that has them, whatever the order of parts, and a scene change asked for
    // by a script happens at the end of the frame with its own time budget.
    e.ok("exec", json!({"code": "world.material('m1', {uniforms={heat=0}, surface='s.albedo *= 1.0 + heat;'}) for _, order in {{'m1', '#fff'}, {'#fff', 'm1'}} do local q = world.spawn({name='two', model=geo.box(1,1,1):mat(order[1]) + geo.sphere(1):mat(order[2])}) q:set('heat', 1) end"}));
    e.ok("play", json!({"steps": [{"exec": "world.after(0.05, function() world.reached = true world.load('main') world.after(0, function() end) end)"}, {"wait": 0.3}, {"expect": "world.reached and world.scene() == 'main' and #world.all('player') == 1"}]}));
    // The compiler must not shortcut `world.a.b`, which would lose the parts of a stored vector.
    e.ok("exec", json!({"code": "world.kept = vec3(1, 2, 3) local f = function() return world.kept.y end assert(f() == 2) world.kept = vec3(4, 5, 6) assert(f() == 5)"}));
    // Two rooms with no door: nothing may be sent from one to the other.
    e.ok("play", json!({"game": "doc", "steps": [{"exec": "for _, b in {{0, -8}, {8, 0}, {0, 8}, {-8, 0}, {0, 0}} do world.spawn({name='w', model=geo.box(if b[1] == 0 then 16 else 0.4, 3, if b[1] == 0 then 0.4 else 16), pos=vec3(b[1] + 200, 1.5, b[2]), body='static'}) end world.spawn({name='f', model=geo.box(18, 0.2, 18), pos=vec3(200, -0.1, 0), body='static'})"}, {"wait": 0.2}, {"exec": "world.g = world.nav({center=vec3(200, 1, 0), size=vec3(16, 3, 16), cell=0.4}) return nil"}, {"expect": "world.g:path(vec3(200, 0, -4), vec3(200, 0, 4)) == nil"}, {"expect": "#world.g:path(vec3(196, 0, -4), vec3(204, 0, -4)) >= 2"}, {"expect": "(function() for i = 1, 50 do if world.g:random(vec3(200, 0, -4), 12).z > 0 then return false end end return true end)()"}, {"expect": "world.g:snap(vec3(200, 0, 1), 4, vec3(200, 0, -4)).z < 0"}]}));
    // A kerb on top of the ground is a step, not a wall.
    e.ok("play", json!({"game": "doc", "steps": [{"exec": "world.spawn({name='f', model=geo.box(12, 0.4, 12), pos=vec3(200, -0.2, 0), body='static'}) world.spawn({name='k', model=geo.box(6, 0.3, 12), pos=vec3(203, 0, 0), body='static'})"}, {"wait": 0.2}, {"exec": "world.g = world.nav({center=vec3(200, 1, 0), size=vec3(12, 3, 12), cell=0.5}) return nil"}, {"expect": "world.g:path(vec3(196, 0, 0), vec3(204, 0.15, 0)) ~= nil"}, {"expect": "world.g:path(vec3(204, 0.15, 0), vec3(196, 0, 0)) ~= nil"}]}));
    // Running backwards is still running: weights stay in range and feet still land.
    e.ok("play", json!({"game": "doc", "steps": [{"exec": "world.steps = 0 world.r = world.spawn('droid', {name='r', params={detail=0.04}, pos=vec3(50, 0, 0), onAnim=function(e, n) if n == 'step' then world.steps += 1 end end}) world.r:blend({idle=0.2, run=0.8}) world.r:animSpeed(-1) return nil"}, {"wait": 3}, {"expect": "(function() local s = 0 for _, a in world.r.animation do s += a.weight end return s > 0.98 and s < 1.02 end)()"}, {"expect": "world.steps >= 6"}, {"expect": "world.r:bone('head').worldPos.y > 1.4"}]}));
    // Things removed by the engine mid-tween do not stop everyone else's updates.
    e.ok("play", json!({"game": "doc", "steps": [{"exec": "local b = world.spawn({name='b', pos=vec3(0, 9, 0)}) local t = world.trail(b, {life=0.05}) world.tween(t, {pos=vec3(0, 5, 0)}, 5) b:destroy() world.ticks = 0 world.onUpdate(function() world.ticks += 1 end) return nil"}, {"wait": 1}, {"expect": "world.ticks > 50"}]}));
    // Spent trails leave nothing behind.
    e.ok("play", json!({"game": "doc", "steps": [{"exec": "world.n0 = #world.all() for i = 1, 40 do local b = world.spawn({name='b', pos=vec3(i, 1, 0)}) world.trail(b, {life=0.1}) world.after(0.1, function() b:destroy() end) end return nil"}, {"wait": 1.2}, {"expect": "#world.all() == world.n0"}]}));
    // The same input gives the same result.
    let run = |e: &mut Engine| e.ok("play", json!({"steps": [{"hold": "W", "for": 0.7}, {"hold": "D", "for": 0.4}, {"log": "world.find('player').pos"}]}))["text"].as_str().unwrap().lines().next().unwrap().to_string();
    assert_eq!(run(&mut e), run(&mut e));
    let r = e.raw("play", json!({"steps": [{"expect": "1 == 2"}]}));
    assert_eq!(r["error"], true, "a failed check must be reported as an error");
}

#[test]
fn mistakes_are_explained() {
    let d = project(&[("game.luau".into(), "return { start = 'main' }".into()), ("scenes/main.luau".into(), "return function(world) end".into()), ("models/bad.luau".into(), "return { build = function(p)\n\treturn geo.box(1, 1, 1, { bevell = 2 })\nend }".into())]);
    let mut e = Engine::new(d.path());
    e.ok("exec", json!({"game": "doc", "code": "return 1"}));
    let t = e.fails("world.spawn('bad')");
    assert!(t.contains("models/bad.luau:2") && t.contains("Did you mean `bevel`"), "{t}");
    assert!(e.fails("world.spawn({poss = vec3(0,0,0)})").contains("Did you mean `pos`"));
    assert!(e.fails("world.spawn('nothing')").contains("nothing"));
    assert!(e.fails("return geo.plane(1,1):subtract(geo.box(1,1,1))").contains("not closed"));
    assert!(e.fails("while true do end").contains("too long"));
    let t = e.fails("world.material('m', {surface = 's.albedo = vec3<f32>(1.0);', colour = 1})");
    assert!(t.contains("colour"), "{t}");
    let t = e.fails("world.post('p', {code = 'color = nope;'})");
    assert!(t.contains("nope"), "{t}");
    // Materials written in place, and the names of a model's own.
    let own = "local m = world.spawn({name='q', model=geo.merge({geo.box(1,1,1):mat('gold'), geo.sphere(1):mat('ice')})})";
    e.ok("exec", json!({"code": format!("{own} m.material = {{ base = 'lava' }} m.material = {{ gold = 'ice' }} m.material = {{ gold = {{ base = 'lava', rough = 0.2 }}, ice = '#ff0000' }}")}));
    assert!(e.fails(&format!("{own} m.material = {{ golf = 'ice' }}")).contains("Did you mean `gold`"));
    assert!(e.fails(&format!("{own} m.material = {{ base = 'lava', roguh = 1 }}")).contains("Did you mean `rough`"));
    assert!(e.fails(&format!("{own} m.play = 3")).contains("is a method"));
    assert!(e.ok("exec", json!({"code": "world.camera.fov = 40 return world.camera.fov"}))["text"].as_str().unwrap().contains("40"));
    assert!(e.fails("world.material('w', { space = 'local' })").contains("object"));
    assert!(e.fails("poly.box(1, 1, 1):pick({ 9 })").contains("no face 9"));
    // Shader mistakes name the author's own line, once, and say what to do.
    let t = e.fails("world.material('m', {surface = [[let a = 1.0;\ns.albedo = vec3<f32>(nois3(c.wpos));]]})");
    assert!(t.contains("surface line 2") && t.contains("Did you mean `noise3`") && t.lines().count() < 6, "{t}");
    let t = e.fails("world.material('m', {uniforms = { tint = '#ff0000' }, surface = [[s.albedo = tint * 2;\ns.rough = tint;]]})");
    assert!(t.contains("surface line"), "{t}");
    let t = e.fails("world.fx({ rate = 5, look = [[color.a = smothstep(0.0, 1.0, t);]] }, {})");
    assert!(t.contains("look line 1") && t.contains("smoothstep"), "{t}");
    let t = e.fails("world.fx({ rate = 5, update = [[p.vel = 1.0;]] }, {})");
    assert!(t.contains("update line 1"), "{t}");
    let t = e.fails("world.texture('t', { code = [[s.height = 0.5\ns.rough = 1.0;]] }) world.material('m', { texture = 't' })");
    assert!(t.contains("code line"), "{t}");
    // A material's own values win over the engine's names.
    e.ok("exec", json!({"code": "world.material('m', { uniforms = { origin = vec3(0,0,0), tint = '#ff0000' }, vertex = 'p += origin;', surface = [[s.albedo = tint + origin;]] }) world.spawn({ name = 'm', model = geo.box(1, 1, 1), material = 'm' })"}));
    e.ok("look", json!({"size": [64, 36]}));
    // They can be set on an object that was given the material, and on one based on another.
    e.ok("exec", json!({"code": "world.material('v', { base = 'lava', uniforms = { crust = 0.2 } }) local a = world.spawn({ name = 'a', model = geo.box(1, 1, 1), material = 'v', set = { hot = '#00ff00' } }) a:set('crust', 0.7)"}));
    assert!(e.fails("world.material('w', { base = 'lavva' })").contains("lava"));
    // Files outside the project are out of reach.
    assert!(e.fails("world.texture('t', {albedo = '../../../etc/passwd'})").contains("inside the game folder"));
    assert!(e.fails("require('../../secrets')").contains("not a valid name"));
    assert!(e.fails("return io.open('/etc/passwd')").contains("nil"));
    // Numbers that are not numbers are refused at the door.
    assert!(e.fails("world.spawn({name='n', pos=vec3(0/0, 1, 0)})").contains("dividing by zero"));
    assert!(e.fails("local b = world.spawn({name='n', model=geo.box(1,1,1), body='dynamic'}) b.vel = vec3(1/0, 0, 0)").contains("dividing by zero"));
    // And the engine is still fine afterwards.
    e.ok("exec", json!({"code": "local n = 0 for _, e in world.all() do if e.name == 'player' or e.name == 'blaster' then n += 1 end end return n, world.camera.rig ~= nil"}));
}

#[test]
fn mcp_handshake_is_fast_and_complete() {
    let t = std::time::Instant::now();
    let mut c = Command::new(env!("CARGO_BIN_EXE_ultra")).arg("mcp").arg("--root").arg(repo()).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let (mut i, mut o) = (c.stdin.take().unwrap(), BufReader::new(c.stdout.take().unwrap()));
    let mut rpc = |v: Value| { writeln!(i, "{v}").unwrap(); let mut l = String::new(); o.read_line(&mut l).unwrap(); serde_json::from_str::<Value>(&l).unwrap() };
    let r = rpc(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}}));
    // Claude Code cuts instructions at 4096 characters.
    assert!(r["result"]["instructions"].as_str().unwrap().len() < 4000);
    let r = rpc(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}));
    assert_eq!(r["result"]["tools"].as_array().unwrap().len(), 7);
    assert!(t.elapsed().as_secs() < 5, "Codex allows ten seconds to start");
    let r = rpc(json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "docs", "arguments": {"topic": "models#sdf"}}}));
    assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("sdf"));
    let _ = c.kill();
    let _ = c.wait();
}

#[test]
fn every_kind_of_sky_survives_drawing_and_not_drawing() {
    let d = project(&[("game.luau".into(), "return { start = 'main' }".into()), ("scenes/main.luau".into(), "return { env = { sky = 'atmosphere' }, build = function(world) world.spawn({name='b', model=geo.box(1,1,1)}) end }".into())]);
    let mut e = Engine::new(d.path());
    for sky in ["'atmosphere'", "'painted'", "'#203040'", "'atmosphere'"] {
        // New meshes make the renderer run while nothing is being drawn.
        e.ok("exec", json!({"game": "doc", "code": format!("world.env({{sky={sky}}}) for i = 1, 3 do world.spawn({{name='s', model=geo.sphere(0.2 + i * 0.1)}}) end"), "run": 0.2}));
        e.ok("look", json!({"size": [96, 64]}));
        e.ok("exec", json!({"code": "world.spawn({name='t', model=geo.torus(1, 0.2)})", "run": 0.1}));
        e.ok("look", json!({"size": [128, 64]}));
    }
}

/// Older Macs offer sixteen samplers and no arrays of textures. Everything has to draw there too.
#[test]
fn everything_draws_within_the_limits_of_older_macs() {
    let d = project(&[]);
    let mut e = Engine::with(d.path(), "low");
    e.ok("project", json!({"action": "new", "game": "low", "template": "fps"}));
    e.ok("look", json!({"game": "low", "size": [160, 90]}));
    e.ok("look", json!({"asset": "materials/glass, materials/carpaint, materials/rock, materials/water, materials/heat_haze, materials/foliage_leaves", "size": [96, 64]}));
    e.ok("look", json!({"asset": "fx/explosion", "frames": 2, "size": [96, 64]}));
    e.ok("look", json!({"asset": "post/crt", "size": [96, 64]}));
    // A material called like a colour is the material: gold reflects, where the colour is only yellow.
    let shot = |e: &mut Engine, m: &str| e.ok("look", json!({"asset": m, "size": [96, 64]}))["images"][0].as_str().unwrap().to_string();
    e.ok("exec", json!({"code": "world.material('yellow_paint', { color = 'gold' })"}));
    assert!(shot(&mut e, "materials/gold") != shot(&mut e, "materials/yellow_paint"));
}

/// Snow lies on open ground and not under a roof, and all of it draws within the limits of older Macs.
#[test]
fn weather_stays_outside() {
    let d = project(&[]);
    let mut e = Engine::with(d.path(), "low");
    e.ok("project", json!({"action": "new", "game": "w", "template": "empty"}));
    e.ok("files", json!({"action": "write", "look": false, "files": {"scenes/hut.luau": "return { env = { sunElevation = 50, sunAzimuth = 200 }, build = function(world) world.spawn({ model = geo.box(60, 1, 60), pos = vec3(0, -0.5, 0), material = '#303030 rough=0.9', body = 'static' }) world.spawn({ model = geo.box(12, 0.4, 12), pos = vec3(8, 4, 0), material = '#303030', body = 'static' }) world.camera.pos = vec3(0, 3, 9) world.camera:lookAt(vec3(1, 0, 0)) end }"}}));
    let light = |e: &mut Engine| {
        let r = e.ok("look", json!({"game": "w", "scene": "hut", "size": [160, 90]}));
        let b = base64::engine::general_purpose::STANDARD.decode(r["images"][0].as_str().unwrap()).unwrap();
        let i = image::load_from_memory(&b).unwrap().to_luma8();
        let mean = |x: u32, y: u32| (0..64).map(|k| i.get_pixel(x + k % 8, y + k / 8).0[0] as f32).sum::<f32>() / 64.0;
        (mean(20, 60), mean(125, 45))
    };
    let (open, roofed) = light(&mut e);
    e.ok("exec", json!({"code": "world.weather({ snow = 1, cover = 0.6, over = 0 })"}));
    let (open2, roofed2) = light(&mut e);
    assert!(open2 > open + 60.0, "open ground turns white: {open} {open2}");
    assert!(roofed2 < roofed + 40.0 && roofed2 < open2 - 60.0, "below the roof it does not: {roofed} {roofed2}, outside {open2}");
    // Rain comes with it: the ground gets darker than it was, and everything about it is accepted by the graphics card.
    e.ok("exec", json!({"code": "world.weather({ rain = 1, cover = 0.9, storm = 1, lightning = 0.5, over = 0, wet = 1, lie = 0 }) world.env({ snow = 0 })"}));
    e.ok("play", json!({"fresh": false, "size": [160, 90], "steps": [{"wait": 1}, {"shot": "rain"}, {"expect": "world.weather().rain == 1"}]}));
}

/// Everything an agent without file tools can do: write, see, get told what is wrong, go back.
#[test]
fn files_are_written_shown_and_brought_back() {
    let d = project(&[]);
    let mut e = Engine::new(d.path());
    e.ok("project", json!({"action": "new", "game": "f", "template": "empty"}));
    let r = e.ok("files", json!({"action": "write", "files": {"models/a.luau": "return { build = function() return geo.box(1, 1, 1):mat('slime') end }", "materials/slime.luau": "return { base = 'lava' }"}}));
    assert_eq!(r["images"].as_array().unwrap().len(), 1, "what was written is shown");
    let r = e.ok("files", json!({"action": "edit", "path": "models/a", "old": "geo.box(1, 1, 1)", "new": "geo.sphere(2)"}));
    assert!(r["text"].as_str().unwrap().contains("size = vec3(4, 4, 4)"), "{}", r["text"]);
    let r = e.raw("files", json!({"action": "write", "path": "scripts/bad.luau", "content": "return { update = function( end }"}));
    assert!(r["error"] == true && r["text"].as_str().unwrap().contains("scripts/bad.luau:1"));
    // A scene that could not be built keeps saying so until it is mended.
    e.raw("files", json!({"action": "write", "look": false, "files": {"scenes/odd.luau": "return function(world) world.spawn({ model = 'nowhere' }) end"}}));
    for _ in 0..2 { let r = e.raw("exec", json!({"game": "f", "scene": "odd", "code": "return 1"})); assert!(r["text"].as_str().unwrap().contains("nowhere"), "{}", r["text"]); }
    let r = e.raw("files", json!({"action": "edit", "path": "models/a", "old": "geo.sphere(3)", "new": "x"}));
    assert!(r["text"].as_str().unwrap().contains("nearest place is:\nreturn { build"), "{}", r["text"]);
    assert_eq!(e.raw("files", json!({"action": "write", "path": "../x.luau", "content": "1"}))["error"], true);
    let h = e.ok("project", json!({"action": "history"}));
    let first = h["text"].as_str().unwrap().lines().find(|l| l.contains("+models/a.luau")).unwrap().split(':').next().unwrap().parse::<u32>().unwrap();
    e.ok("project", json!({"action": "restore", "to": first, "path": "models/a"}));
    assert!(e.ok("files", json!({"action": "read", "path": "models/a"}))["text"].as_str().unwrap().contains("geo.box"));
}

#[test]
fn files_from_other_programs_come_in() {
    let d = project(&[]);
    let mut e = Engine::new(d.path());
    e.ok("project", json!({"action": "new", "game": "i", "template": "empty"}));
    let to = d.path().join("games/i/files");
    std::fs::create_dir_all(&to).unwrap();
    for f in ["post.fbx", "roof.obj", "roof.mtl"] { std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files").join(f), to.join(f)).unwrap(); }
    // Centimetres become metres, bones lose their program's prefix, the clip bends the upper half.
    e.ok("play", json!({"game": "i", "steps": [
        {"exec": "world.post = world.spawn({ model = 'files/post.fbx', pos = vec3(0, 0, 0) }) world.info = world.modelInfo('files/post.fbx') world.roof = world.modelInfo('files/roof.obj')"},
        {"expect": "(world.info.size - vec3(0.4, 2, 0.4)):length() < 0.001"}, {"expect": "world.info.tris == 28 and world.roof.tris == 6"},
        {"expect": "table.concat(world.info.bones, ' ') == 'base top' and world.info.clips[1] == 'nod'"},
        {"exec": "world.post:play('nod', { loop = false })"}, {"wait": 2.1},
        {"expect": "(world.post:bone('top').pos - vec3(0, 1, 0)):length() < 0.01"}
    ]}));
}

#[test]
fn things_in_the_wrong_place_are_found() {
    let d = project(&[]);
    let mut e = Engine::new(d.path());
    e.ok("project", json!({"action": "new", "game": "p", "template": "empty"}));
    let scene = |extra: &str| format!("return function(world) world.env({{ gi = false }})
        world.spawn({{ name = 'floor', model = geo.box(30, 1, 30), pos = vec3(0, -0.5, 0), material = '#808080', body = 'static' }})
        world.spawn({{ name = 'table', model = geo.box(2, 0.8, 1), pos = vec3(0, 0.4, 0), body = 'static' }})
        world.spawn({{ name = 'vase', model = geo.cylinder(0.1, 0.3), pos = vec3(0, 0.95, 0) }})
        world.spawn({{ name = 'wall', model = geo.box(10, 3, 0.2), pos = vec3(0, 1.5, -5), body = 'static' }})
        world.spawn({{ name = 'clock', model = geo.cylinder(0.2, 0.05), pos = vec3(-2, 2, -4.875), rot = vec3(90, 0, 0) }})
        world.spawn({{ name = 'drone', floating = true, model = geo.sphere(0.2), pos = vec3(0, 6, 5) }})
        world.spawn('droid', {{ name = 'bot', pos = vec3(3, 0.02, 6), body = 'character' }})
        {extra} end");
    let w = e.ok("files", json!({"action": "write", "look": false, "path": "scenes/a.luau", "content": scene("")}));
    assert!(!w["text"].as_str().unwrap().contains("placement"), "a sound scene is left in peace: {}", w["text"]);
    let w = e.ok("files", json!({"action": "write", "look": false, "path": "scenes/a.luau", "content": scene("
        world.spawn({ name = 'cup', model = geo.cylinder(0.05, 0.1), pos = vec3(0.6, 1.05, 0) })
        world.spawn({ name = 'picture', model = geo.box(1, 0.7, 0.05), pos = vec3(1, 1.6, -4.8) })
        world.spawn({ name = 'barrel', model = geo.cylinder(0.4, 1), pos = vec3(-4, 0.2, 2), body = 'dynamic' })
        for i = 1, 2 do world.spawn({ name = 'crate', model = geo.box(1, 1, 1), pos = vec3(5, 0.5, 2), body = 'static' }) end
        world.spawn({ name = 'tile', model = geo.box(2, 0.4, 2), pos = vec3(14.9, -0.2, -8), material = '#a02020' })
        world.spawn({ name = 'gem', model = geo.sphere(0.08), pos = vec3(2, 0.3, -5) })")}));
    let t = w["text"].as_str().unwrap();
    for want in ["cup#1 at (0.6, 1.0, 0.0) floats 0.20 m above table#1", "picture#1", "0.07 m away from wall#1", "barrel#1 is stuck 0.", "crate#1 and crate#2 stand in the same place", "gem#1 at (2.0, 0.3, -5.0) is 100% inside wall#1", "which flickers"] { assert!(t.contains(want), "missing: {want}\n{t}"); }
    for no in ["vase", "clock", "drone", "bot#", "table#1 at"] { assert!(!t.contains(no), "wrongly blamed: {no}\n{t}"); }
    // Pictures say where they were taken from and how bright they are.
    let r = e.ok("look", json!({"game": "p", "scene": "a", "names": true, "grid": true, "size": [320, 180], "views": [{"pos": [4, 4, 9], "look": [0, 0, 0]}]}));
    assert!(r["text"].as_str().unwrap().contains("camera at vec3(4.000, 4.000, 9.000)") && r["text"].as_str().unwrap().contains("brightness 0."), "{}", r["text"]);
    assert_eq!(e.ok("exec", json!({"code": "world.find('__grid') == nil"}))["text"], "true", "the grid goes again");
    let dark = e.ok("exec", json!({"code": "world.env({ sky = '#000000', sun = 0, ambient = 0 })", "shot": true}));
    assert!(dark["text"].as_str().unwrap().contains("TOO DARK"), "{}", dark["text"]);
}

#[test]
fn brains_decide_and_say_why() {
    let d = project(&[]);
    let mut e = Engine::new(d.path());
    e.ok("project", json!({"action": "new", "game": "b", "template": "empty"}));
    e.ok("files", json!({"action": "write", "look": false, "files": {
        "brains/guard.luau": "return { start = 'patrol', params = { speed = 2.4 }, see = { range = 14, angle = 120, memory = 2 }, hear = true, states = { patrol = { update = function(self) self:wander(6) end }, look = { update = function(self) self:walk(self.spot, 3) end, enter = function(self) self.spot = self.heard end }, chase = { update = function(self) self:walk(self.lastSeen, self.speed * 1.6, { near = 1.5 }) end } }, rules = { { from = { 'patrol', 'look' }, to = 'chase', when = function(self) return self.sees end, why = 'sees the player' }, { from = 'patrol', to = 'look', when = function(self) return self.heard ~= nil end, why = 'heard something' }, { from = 'chase', to = 'patrol', when = function(self) return not self.target end, why = 'lost the player' } } }",
        "scenes/a.luau": "return function(world) world.env({ gi = false }) world.spawn({ name = 'floor', model = geo.box(40, 1, 40), pos = vec3(0, -0.5, 0), body = 'static' }) world.spawn({ name = 'wall', model = geo.box(8, 3, 0.4), pos = vec3(0, 1.5, 0), body = 'static' }) world.spawn('droid', { name = 'player', pos = vec3(0, 0.05, 6), body = 'character', tags = { 'player' } }) world.spawn('droid', { name = 'guard', pos = vec3(0, 0.05, -5), rot = vec3(0, 180, 0), body = 'character', brain = 'guard' }) end"}}));
    let r = e.ok("play", json!({"game": "b", "scene": "a", "steps": [
        {"wait": 0.5}, {"expect": "rawget(world.find('guard'), '_brain').state == 'patrol'"},
        {"exec": "world.alert(vec3(6, 0, -8), 30)"}, {"wait": 0.5}, {"expect": "rawget(world.find('guard'), '_brain').state == 'look'"},
        {"exec": "world.find('player').pos = vec3(5, 0.05, -9)"}, {"wait": 1.5}, {"expect": "rawget(world.find('guard'), '_brain').state == 'chase'"},
        {"exec": "world.find('player').pos = vec3(-17, 0.05, 15)"}, {"wait": 4}, {"expect": "rawget(world.find('guard'), '_brain').state == 'patrol'"}]}));
    assert!(!r["text"].as_str().unwrap().contains("FAIL"));
    let l = e.ok("inspect", json!({"game": "b", "logic": true}));
    let l = l["text"].as_str().unwrap();
    for want in ["guard#1 brain guard: patrol for", "because: lost the player", "patrol > look (heard something)", "look > chase (sees the player)"] { assert!(l.contains(want), "{want}\n{l}"); }
}

#[test]
fn cameras_menus_saves_and_feeling() {
    let d = project(&[]);
    let mut e = Engine::new(d.path());
    e.ok("project", json!({"action": "new", "game": "m", "template": "empty"}));
    e.ok("files", json!({"action": "write", "look": false, "files": {
        "game.luau": "return { title = 'M', start = 'a', controls = { { 'W A S D', 'Move' }, { 'Space', 'Jump' }, { 'dash', 'Dash' } }, input = { dash = { 'Q', 'PadB' } }, menu = { save = function() return { p = world.find('a').pos } end, load = function(d) world.got = d.p end } }",
        "scenes/a.luau": "return function(world) world.env({ gi = false }) world.spawn({ name = 'floor', model = geo.box(60, 1, 60), pos = vec3(0, -0.5, 0), body = 'static' }) A = world.spawn({ name = 'a', model = geo.box(1, 2, 1), pos = vec3(0, 1, 0), body = 'kinematic' }) B = world.spawn({ name = 'b', model = geo.box(1, 2, 1), pos = vec3(6, 1, -6), body = 'kinematic' }) world.spawn({ name = 'wall', model = geo.box(10, 6, 0.5), pos = vec3(0, 3, 20), body = 'static' }) end"}}));
    e.ok("play", json!({"game": "m", "scene": "a", "steps": [
        // Inside the dead zone the camera rests; beyond it follows; a group stays in the picture; walls and limits hold.
        {"exec": "world.camera.rig = world.rigs.follow(A, { offset = vec3(0, 5, 10), dead = 0.4, smooth = 0.1 })"}, {"wait": 0.5}, {"exec": "cx = world.camera.pos.x A.pos += vec3(1, 0, 0)"}, {"wait": 1}, {"expect": "math.abs(world.camera.pos.x - cx) < 0.05"},
        {"exec": "A.pos += vec3(8, 0, 0)"}, {"wait": 1.5}, {"expect": "world.camera.pos.x > 3 and world.camera.pos.x < 9"},
        {"exec": "A.pos = vec3(0, 1, 0) B.pos = vec3(25, 1, -20) world.camera.rig = world.rigs.follow({ A, B }, { offset = vec3(0, 5, 10), group = { pad = 2, min = 5, max = 80 } })"}, {"wait": 2}, {"expect": "world.camera.toScreen(A.pos) ~= nil and world.camera.toScreen(B.pos) ~= nil"},
        {"exec": "world.camera.rig = world.rigs.follow(A, { offset = vec3(0, 4, 30) })"}, {"wait": 0.5}, {"expect": "world.camera.pos.z < 20"},
        {"exec": "world.camera.rig = world.rigs.follow(A, { offset = vec3(0, 4, 12), confine = { min = vec3(-5, 0, -5), max = vec3(5, 3, 8) } })"}, {"wait": 0.5}, {"expect": "world.camera.pos.y <= 3.01 and world.camera.pos.z <= 8.01"},
        {"exec": "p0 = world.camera.pos world.camera.to(world.rigs.side(A, { distance = 12 }), { time = 1 })"}, {"wait": 0.5}, {"exec": "mid = world.camera.pos"}, {"wait": 0.8}, {"expect": "mid:dist(p0) > 0.3 and mid:dist(world.camera.pos) > 0.3"},
        // Shaking leaves a camera without a rig exactly where it was.
        {"exec": "world.camera.rig = nil world.camera.pos = vec3(0, 3, 9) world.camera.shake(1) world.feel('hit_heavy', { entity = A, dir = vec3(1, 0, 0) })"}, {"wait": 2.5}, {"expect": "world.camera.pos:dist(vec3(0, 3, 9)) < 0.001"}, {"expect": "world.timeScale() == 1 and A.scale:dist(vec3(1, 1, 1)) < 0.001"},
        // Walking somewhere by itself, seen from outside.
        {"exec": "P = world.spawn({ name = 'player', model = geo.box(0.6, 1.8, 0.6):move(vec3(0, 0.9, 0)), pos = vec3(-6, 0.05, 4), body = 'character' }) world.onUpdate(function() P:walk(input.move() * 5) end) world.camera.rig = world.rigs.top(P)"}, {"goto": [-12, 0, -6]}, {"expect": "P.pos:dist(vec3(-12, 0, -6)) < 1.7"}, {"exec": "world.camera.rig = nil world.camera.pos = vec3(0, 3, 9)"},
        // Another key for jumping, chosen in the menu as a player does.
        {"tap": "Escape"}, {"wait": 0.05}, {"tap": "Down"}, {"tap": "Down"}, {"tap": "Down"}, {"tap": "Down"}, {"tap": "Enter"}, {"tap": "Down"}, {"tap": "Down"}, {"tap": "Down"}, {"tap": "Down"}, {"tap": "Enter"}, {"tap": "F"}, {"tap": "Escape"}, {"tap": "Down"}, {"tap": "Enter"}, {"tap": "Enter"}, {"tap": "Escape"}, {"tap": "Escape"},
        {"exec": "jumps = 0 world.onUpdate(function() if input.pressed('jump') then jumps += 1 end end)"}, {"tap": "Space"}, {"expect": "jumps == 0"}, {"tap": "F"}, {"expect": "jumps == 1 and input.name('jump') == 'F'"},
        {"expect": "world.saves()[1].name == 'slot1' and world.loadSave('slot1').p == vec3(0, 1, 0)"}
    ]}));
    let t = e.fails("world.save('x', { who = { it = A } })");
    assert!(t.contains("data.who.it is an entity"), "{t}");
    // Every preset runs.
    e.ok("exec", json!({"code": "for _, f in __engine.list('feel') do world.feel(f, { at = vec3(0, 1, 0), entity = A, text = '-1' }) end", "run": 1.5}));
}

/// Hand edits find their object again after the scene has been rewritten around them.
#[test]
fn hand_edits_survive_a_rewrite() {
    let d = project(&[]);
    let mut e = Engine::new(d.path());
    e.ok("project", json!({"action": "new", "game": "h", "template": "empty"}));
    let list = "(function() local o = {} for _, e in world.all() do if e.name == 'crate' then table.insert(o, `{math.round(e.pos.x * 10)}/{math.round(e.pos.z * 10)}/{e:getScript('spin').speed}`) end end table.sort(o) return table.concat(o, ' ') end)()";
    let put = |e: &mut Engine, first: &str, dx: f32| { e.ok("files", json!({"action": "write", "look": false, "path": "scenes/a.luau", "content": format!("return function(world) world.env({{ gi = false }}) {first} for i = 1, 3 do world.spawn('crate', {{ pos = vec3(i * 2 + {dx}, 0.5, 0) }}) end end")})); };
    e.ok("files", json!({"action": "write", "look": false, "files": {"prefabs/crate.luau": "return { model = geo.box(1, 1, 1), script = 'spin' }", "scripts/spin.luau": "return { params = { speed = 1 } }", "scenes/a.edits.luau": "return { change = { ['crate#2'] = { was = vec3(4, 0.5, 0), pos = vec3(4, 0.5, 3), scripts = { spin = { speed = 7 } } }, ['crate#3'] = { was = vec3(6, 0.5, 0), gone = true } } }"}}));
    put(&mut e, "", 0.0);
    let see = |e: &mut Engine| e.ok("exec", json!({"game": "h", "scene": "a", "code": list}))["text"].as_str().unwrap().to_string();
    assert_eq!(see(&mut e), "\"20/0/1 40/30/7\"");
    put(&mut e, "world.spawn('crate', { pos = vec3(-6, 0.5, 0) })", 0.0);
    assert_eq!(see(&mut e), "\"-60/0/1 20/0/1 40/30/7\"", "one more crate before them changes nothing");
    put(&mut e, "", 0.3);
    assert_eq!(see(&mut e), "\"23/0/1 40/30/7\"", "a little to the side is still the same crate");
    e.ok("files", json!({"action": "write", "look": false, "path": "prefabs/crate.edits.luau", "content": "return { scripts = { spin = { speed = 3 } } }"}));
    assert_eq!(see(&mut e), "\"23/0/3 40/30/7\"", "changes to all of a kind lie below those to one");
}

/// A stand-in for Poly Haven answers here, in the shapes the real one uses.
#[test]
fn free_assets_are_found_and_fetched() {
    use std::io::Read;
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.local_addr().unwrap());
    let mut png = Vec::new();
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(8, 8, image::Rgb([170, 90, 60]))).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    let obj = { let mut b: Vec<u8> = Vec::new(); for p in [[-0.4f32, 0.0, 0.0], [0.4, 0.0, 0.0], [0.0, 0.5, 0.0]] { for x in p { b.extend(x.to_le_bytes()); } } for i in [0u16, 1, 2] { b.extend(i.to_le_bytes()); } b };
    let gltf = json!({"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}], "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}], "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [-0.4, 0, 0], "max": [0.4, 0.5, 0]}, {"bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR"}], "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": 36}, {"buffer": 0, "byteOffset": 36, "byteLength": 6}], "buffers": [{"uri": "stool.bin", "byteLength": 42}]}).to_string().into_bytes();
    let info = |p: &str, n: usize| json!({"url": format!("{base}/dl/{p}"), "size": n});
    let pages: Vec<(String, Vec<u8>)> = vec![
        ("/assets?t=models".into(), json!({"wooden_stool": {"name": "Wooden Stool", "tags": ["wood"], "categories": ["seating"], "authors": {"A Maker": "All"}, "dimensions": [800, 1, 500]}, "bad": {"name": "Bad Stool", "authors": {}}, "rock": {"name": "Rock", "tags": ["stone"]}}).to_string().into()),
        ("/assets?t=textures".into(), json!({"brick": {"name": "Brick", "dimensions": [1800, 1800], "authors": {"C": "All"}}}).to_string().into()),
        ("/assets?t=hdris".into(), b"{}".to_vec()),
        ("/files/wooden_stool".into(), json!({"gltf": {"1k": {"gltf": {"url": format!("{base}/dl/stool_1k.gltf"), "size": gltf.len(), "include": {"stool.bin": info("stool.bin", obj.len())}}}}}).to_string().into()),
        ("/files/bad".into(), json!({"gltf": {"1k": {"gltf": {"url": format!("{base}/dl/stool_1k.gltf"), "size": gltf.len(), "include": {"../../../evil.txt": info("stool.bin", obj.len())}}}}}).to_string().into()),
        ("/files/brick".into(), json!({"Diffuse": {"1k": {"png": info("a.png", png.len())}}, "arm": {"1k": {"png": info("a.png", png.len())}}}).to_string().into()),
        ("/dl/stool_1k.gltf".into(), gltf.clone()), ("/dl/stool.bin".into(), obj.clone()), ("/dl/a.png".into(), png.clone())];
    std::thread::spawn(move || for mut c in server.incoming().flatten() {
        let mut b = [0u8; 4096];
        let n = c.read(&mut b).unwrap_or(0);
        let path = String::from_utf8_lossy(&b[..n]).split(' ').nth(1).unwrap_or("").to_string();
        let body = pages.iter().find(|p| p.0 == path).map(|p| &p.1);
        let _ = write!(c, "HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", if body.is_some() { "200 OK" } else { "404 Not Found" }, body.map_or(0, |b| b.len()));
        let _ = c.write_all(body.map_or(&[], |b| b));
    });
    let d = project(&[]);
    let mut c = Command::new(env!("CARGO_BIN_EXE_ultra")).arg("engine").arg("--root").arg(d.path()).env("ULTRA_MUTE", "1").env("ULTRA_POLYHAVEN", &base).env("NO_PROXY", "127.0.0.1").env("no_proxy", "127.0.0.1").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    let (i, o) = (c.stdin.take().unwrap(), BufReader::new(c.stdout.take().unwrap()));
    let mut e = Engine(c, i, o);
    e.ok("project", json!({"action": "new", "game": "a", "template": "empty"}));
    let f = e.ok("project", json!({"action": "find", "text": "wooden stools"}));
    assert!(f["text"].as_str().unwrap().starts_with("wooden_stool (model, 0.80 x 0.50 x 0.00 m)"), "{}", f["text"]);
    e.ok("project", json!({"action": "get", "id": "wooden_stool"}));
    e.ok("project", json!({"action": "get", "id": "brick"}));
    let bad = e.raw("project", json!({"action": "get", "id": "bad"}));
    assert!(bad["error"] == true && bad["text"].as_str().unwrap().contains("refused"), "{}", bad["text"]);
    let r = e.ok("exec", json!({"game": "a", "code": "(function() world.spawn('wooden_stool', { material = 'brick' }) return world.modelInfo('wooden_stool').size end)()"}));
    assert!(r["text"].as_str().unwrap().contains("vec3(0.8, 0.5, 0)"), "{}", r["text"]);
    assert!(std::fs::read_to_string(d.path().join("games/a/files/CREDITS.txt")).unwrap().contains("Wooden Stool\" by A Maker, CC0"));
}

#[test]
fn a_review_names_what_is_missing() {
    let d = project(&[]);
    let mut e = Engine::new(d.path());
    e.ok("project", json!({"action": "new", "game": "r", "template": "empty"}));
    e.ok("files", json!({"action": "write", "look": false, "files": {"game.luau": "return { title = 'New game', start = 'a' }", "scenes/a.luau": "return function(world) world.env({ gi = false }) world.spawn({ name = 'floor', model = geo.box(20, 1, 20), pos = vec3(0, -0.5, 0), body = 'static' }) world.spawn({ name = 'cube', model = geo.box(1, 1, 1), pos = vec3(0, 3, 0) }) end"}}));
    let r = e.raw("project", json!({"action": "review", "game": "r", "steps": [{"wait": 0.2}, {"shot": "a"}]}));
    let t = r["text"].as_str().unwrap();
    for want in ["NOT FINISHED", "never told the keys", "it is silent", "cube#1", "Scorecard"] { assert!(t.contains(want), "{want}\n{t}"); }
    assert_eq!(r["images"].as_array().unwrap().len(), 1);
}

#[test]
fn two_players_share_a_world() {
    let d = project(&[]);
    let mut e = Engine::new(d.path());
    e.ok("project", json!({"action": "new", "game": "n", "template": "empty"}));
    e.ok("files", json!({"action": "write", "look": false, "files": {
        "prefabs/pawn.luau": "return { model = geo.box(1, 1, 1), body = 'character', tags = { 'pawn' }, scripts = { 'pawn' } }",
        "scripts/pawn.luau": "return { update = function(self) local e = self.entity if e.mine then e:walk(input.move() * 4) if input.pressed('F') then e.hp = 40 world.net.send('hi', { a = 1 }) end end end }",
        "scenes/arena.luau": "return function(world) world.spawn({ name = 'floor', model = geo.plane(40, 40), body = 'static' }) world.net.receive('hi', function(d, from) world.heard = from * 10 + d.a end) world.on('net joined', function(id) if world.net.isHost then world.net.spawn('pawn', { pos = vec3(id, 0, 0), owner = id, data = { hp = 100 }, sync = { 'hp' }, name = 'pawn' .. id }) end end) end"}}));
    e.ok("play", json!({"game": "n", "scene": "arena",
        "steps": [{"exec": "world.net.start({ port = 47817 })"}, {"until": "world.find('pawn2') ~= nil", "for": 30}, {"until": "world.heard ~= nil", "for": 20}, {"wait": 0.5}, {"expect": "world.heard == 21"}, {"expect": "world.find('pawn2').hp == 40"}, {"expect": "world.find('pawn2').pos.z < -1"}],
        "guests": [[{"exec": "world.net.join('127.0.0.1:47817')"}, {"until": "world.find('pawn2') ~= nil", "for": 30}, {"expect": "world.find('pawn2').mine"}, {"hold": ["W"], "for": 0.6}, {"tap": "F"}, {"wait": 1}]]}));
}

#[test]
fn cars_drive_things_float_and_scenes_play() {
    let d = project(&[]);
    let mut e = Engine::new(d.path());
    e.ok("project", json!({"action": "new", "game": "s", "template": "empty"}));
    e.ok("files", json!({"action": "write", "look": false, "files": {"scenes/a.luau": "return function(world) world.spawn({ name = 'floor', model = geo.box(80, 1, 80), pos = vec3(0, -0.5, 0), body = 'static' }) world.water({ level = -2, size = 60, center = vec3(0, -2, -80), waves = 0.2 }) world.spawn('buggy', { name = 'car', pos = vec3(0, 0.3, 0) }) world.spawn({ name = 'cork', model = geo.box(1, 1, 1), pos = vec3(0, 0, -80), body = { type = 'dynamic', mass = 200 } }) world.spawn({ name = 'lead', model = geo.box(1, 1, 1), pos = vec3(5, 0, -80), body = { type = 'dynamic', mass = 4000 } }) world.rope({ from = vec3(3, 4, 3), length = 2 }).name = 'rope' end"}}));
    e.ok("play", json!({"game": "s", "scene": "a", "steps": [
        {"wait": 3}, {"exec": "world.parked = world.find('car').pos"}, {"expect": "world.find('car').vehicle.grounded == 4"},
        {"expect": "math.abs(world.find('cork').pos.y + 2) < 0.8"}, {"expect": "world.find('lead').pos.y < -4"}, {"expect": "world.find('rope'):point(0, 1).y < 2.3"},
        {"wait": 1}, {"expect": "world.find('car').pos:dist(world.parked) < 0.1"},
        {"hold": ["W"], "for": 1.5}, {"expect": "world.find('car').vehicle.speed > 6"}, {"expect": "world.find('car').pos.z < world.parked.z - 3"}, {"hold": ["W", "D"], "for": 0.8}, {"expect": "world.find('car').rot.y < -8"},
        {"hold": ["Space"], "for": 3.5}, {"expect": "math.abs(world.find('car').vehicle.speed) < 1.5"},
        {"exec": "world.sequence({ length = 1, camera = { { 0, pos = vec3(0, 5, 9), look = 'car' }, { 1, pos = vec3(4, 5, 9), look = 'car' } }, events = { { 0.5, 'half' } } }) world.on('half', function() world.half = true end)"}, {"wait": 0.6}, {"expect": "world.half and world.playing ~= nil and world.camera.pos.x > 1"}, {"wait": 0.6}, {"expect": "world.playing == nil"}
    ]}));
}

#[test]
fn every_template_plays() {
    let d = project(&[]);
    let mut e = Engine::new(d.path());
    for t in ["empty", "fps", "topdown", "openworld"] {
        let g = format!("new_{t}");
        e.ok("project", json!({"action": "new", "game": g, "template": t}));
        let steps = if t == "empty" { json!([{"wait": 0.5}, {"expect": "world.find('cube') ~= nil"}]) } else { json!([{"wait": 0.4}, {"exec": "world.p0 = world.find('player').pos"}, {"hold": ["W", "Mouse1"], "for": 1.0}, {"expect": "world.find('player').pos:dist(world.p0) > 1"}, {"expect": "math.abs(world.find('player').pos.y - world.p0.y) < 3"}]) };
        e.ok("play", json!({"game": g, "steps": steps}));
        // Looking at a prefab whose script takes the camera leaves nothing behind.
        if t == "fps" {
            let state = |e: &mut Engine| e.ok("exec", json!({"code": "local n = 0 for _, e in world.all() do if e.name == 'player' or e.name == 'blaster' then n += 1 end end return n, world.camera.rig ~= nil"}))["text"].as_str().unwrap().trim().to_string();
            let was = state(&mut e);
            e.ok("look", json!({"asset": "prefabs/player", "thumb": true, "size": [96, 64]}));
            e.ok("look", json!({"asset": "fx/sparks", "frames": 2, "size": [96, 64]}));
            assert_eq!(state(&mut e), was);
        }
    }
}

#[test]
fn exports_are_one_file_that_runs_alone() {
    let scene = "return function(world) world.spawn({ name = 'cube', model = geo.box(1, 1, 1) }) world.camera.pos = vec3(2, 2, 3) world.camera:lookAt(vec3(0, 0, 0)) end";
    let d = project(&[("game.luau".into(), "return { title = 'My Game!', start = 'main' }".into()), ("scenes/main.luau".into(), scene.into())]);
    // Stands in for the Mac program, which this computer cannot run anyway.
    let p = d.path().join(".ultra/players/mac");
    std::fs::create_dir_all(&p).unwrap();
    std::fs::write(p.join("ultra"), "mac program").unwrap();
    let out = d.path().join("out");
    let run = |t: &str| Command::new(env!("CARGO_BIN_EXE_ultra")).args(["export", "doc", t]).arg(&out).arg("--root").arg(d.path()).output().unwrap();
    let here = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "mac" } else { "linux" };
    let r = run(here);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));

    if here == "linux" {
        // Somewhere else entirely, with nothing but the file.
        let away = tempfile::tempdir().unwrap();
        let exe = away.path().join("game");
        std::fs::copy(out.join("my-game-linux"), &exe).unwrap();
        for _ in 0..2 {
            let r = Command::new(&exe).env("ULTRA_DATA", away.path().join("data")).env("ULTRA_SHOT", away.path().join("shot.jpg")).current_dir(away.path()).output().unwrap();
            assert!(r.status.success(), "{}{}", String::from_utf8_lossy(&r.stdout), String::from_utf8_lossy(&r.stderr));
            assert!(std::fs::metadata(away.path().join("shot.jpg")).unwrap().len() > 2000);
        }
        let r = run("mac");
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        let zip = std::fs::read(out.join("My Game (Mac).zip")).unwrap();
        for n in ["My Game.app/Contents/Info.plist", "My Game.app/Contents/MacOS/doc", "My Game.app/Contents/Resources/game.pack", "My Game.app/Contents/Resources/icon.icns"] { assert!(zip.windows(n.len()).any(|w| w == n.as_bytes()), "{n}"); }
        // Somebody's own file is never replaced.
        std::fs::write(out.join("my-game-linux"), "thesis").unwrap();
        assert!(!run("linux").status.success());
        assert_eq!(std::fs::read_to_string(out.join("my-game-linux")).unwrap(), "thesis");
    }
}
