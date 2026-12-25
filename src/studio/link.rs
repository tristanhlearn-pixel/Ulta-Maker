//! Lets an AI agent work in the open window and see what the user has selected.
use super::Studio;
use crate::script;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

/// A request, and where to send the answer.
type Job = (String, Value, mpsc::Sender<Value>);
pub struct Link(mpsc::Receiver<Job>);

/// Accepts connections from this computer only, and only with the key written to `.ultra/live.json`.
pub fn listen(root: &Path) -> std::io::Result<Link> {
    let (tx, rx) = mpsc::channel();
    let l = std::net::TcpListener::bind(("127.0.0.1", 0))?;
    let rnd = || std::hash::BuildHasher::hash_one(&std::collections::hash_map::RandomState::new(), SystemTime::now());
    let key = format!("{:016x}{:016x}", rnd(), rnd());
    let dir = root.join(".ultra");
    std::fs::create_dir_all(&dir)?;
    let file = dir.join("live.json");
    std::fs::write(&file, "")?;
    #[cfg(unix)]
    std::fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    std::fs::write(&file, json!({"port": l.local_addr()?.port(), "key": key}).to_string())?;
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
    Ok(Link(rx))
}

/// What the user is looking at, in words an agent can act on.
pub fn context(world: &World) -> String {
    describe(world, world.resource::<Studio>())
}

pub fn describe(world: &World, s: &Studio) -> String {
    let mut t = match (&s.game, &s.scene) { (Some(g), Some(c)) => format!("open: games/{g}, scene {c}"), _ => "no game is open".into() };
    if let Some(a) = s.tab.checked_sub(1).and_then(|i| s.tabs.get(i)) { t += &format!("\neditor tab: {}", a.path.display()); }
    if let Some(m) = &s.modeler { t += "\n"; t += &m.context(); }
    match s.selected.filter(|e| world.get_entity(*e).is_ok()) {
        Some(e) => {
            let p = world.get::<Transform>(e).map_or(Vec3::ZERO, |t| t.translation);
            t += &format!("\nselected by the user: {} at ({:.2}, {:.2}, {:.2}), get it with world.byId({})", world.get::<Name>(e).map_or("unnamed".into(), |n| n.to_string()), p.x, p.y, p.z, e.to_bits());
        }
        None => t += "\nnothing is selected",
    }
    if !s.tried.is_empty() { t += "\nchanged while playing, not kept yet:\n"; for x in &s.tried { t += &format!("{}\n", x.text); } }
    if s.edits != s.saved { t += "\nunsaved changes made by hand:\n"; t += &s.edits.to_luau(); }
    t
}

pub fn serve(world: &mut World) {
    while let Some((op, a, out)) = world.get_non_send::<Link>().and_then(|l| l.0.try_recv().ok()) {
        let say = |t: String, e: bool| json!({"text": t, "error": e, "images": []});
        let who = context(world);
        let ready = world.get_non_send::<script::Vm>().is_some();
        match op.as_str() {
            "exec" | "inspect" if !ready => { let _ = out.send(say(format!("ERROR {who}. Ask the user to open a game, or leave out `live`"), true)); }
            "exec" => {
                let c = a["code"].as_str().unwrap_or_default();
                world.resource_mut::<Studio>().say("in", format!("agent> {c}"));
                let r = script::exec(world, c, Duration::from_secs(20));
                let _ = out.send(match r { Ok(t) => say(if t.is_empty() { "ok".into() } else { t }, false), Err(e) => say(format!("ERROR {e}"), true) });
            }
            "inspect" => {
                let text = crate::agent::scene_summary(world);
                let _ = out.send(say(format!("{who}\n{text}"), false));
            }
            "look" => {
                // The scene without the panels around it, if it is showing.
                let s = world.resource::<Studio>();
                let shot = s.picture.as_ref().filter(|_| s.page == super::Page::Edit && s.tab == 0).map_or_else(Screenshot::primary_window, |p| Screenshot::image(p.0.clone()));
                world.spawn(shot).observe(move |s: On<ScreenshotCaptured>| {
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

/// Sends one request to an open window.
pub fn ask(root: &Path, op: &str, args: &Value) -> Result<Value, String> {
    let none = "Ultra Maker is not open. The user can start it with `./ultra edit <game>` or by opening the application; or leave out `live`";
    let v: Value = std::fs::read_to_string(root.join(".ultra/live.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).ok_or(none)?;
    let mut s = std::net::TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], v["port"].as_u64().unwrap_or(0) as u16)), Duration::from_secs(2)).map_err(|_| none)?;
    writeln!(s, "{}", json!({"key": v["key"], "op": op, "args": args})).map_err(|e| e.to_string())?;
    let mut l = String::new();
    BufReader::new(s).read_line(&mut l).map_err(|e| e.to_string())?;
    serde_json::from_str(&l).map_err(|_| none.into())
}
