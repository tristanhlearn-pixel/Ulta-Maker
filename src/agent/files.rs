//! Files over MCP, for agents that have no file tools of their own, and for the others a shorter way:
//! what is written gets built, checked and shown in the same answer.
use super::{Look, Out, Reply, Session, args, history, look_asset, settle, sheet};
use crate::app::TICK;
use crate::script;
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

const KINDS: [&str; 20] = ["scenes", "prefabs", "scripts", "brains", "feel", "talks", "quests", "lang", "models", "materials", "textures", "anims", "fx", "sounds", "terrains", "post", "sequences", "animators", "lib", "files"];
const TEXT: [&str; 7] = ["luau", "wgsl", "json", "txt", "md", "csv", "gltf"];
const DATA: [&str; 13] = ["png", "jpg", "jpeg", "webp", "hdr", "exr", "glb", "bin", "wav", "mp3", "ogg", "ttf", "otf"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    old: String,
    new: String,
    #[serde(default)]
    all: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct A {
    action: String,
    game: Option<String>,
    path: Option<String>,
    paths: Option<Vec<String>>,
    content: Option<String>,
    files: Option<BTreeMap<String, String>>,
    edits: Option<Vec<Edit>>,
    old: Option<String>,
    new: Option<String>,
    to: Option<String>,
    text: Option<String>,
    from: Option<usize>,
    lines: Option<usize>,
    #[serde(default)]
    base64: bool,
    #[serde(default = "super::yes")]
    look: bool,
}

/// Needs only the disk, so it can be answered without starting the renderer.
pub fn is_quiet(action: &str) -> bool {
    matches!(action, "read" | "list" | "search")
}

/// A place an agent named, inside a game or the library.
struct Spot {
    /// `None` for the library.
    game: Option<String>,
    /// Below the game's or the library's folder, with its extension.
    rel: String,
    at: PathBuf,
}

fn spot(root: &Path, game: Option<&str>, path: &str) -> Result<Spot, String> {
    let p = path.trim().replace('\\', "/");
    let p = p.trim_start_matches("./").trim_end_matches('/');
    let (game, rest) = if let Some(r) = p.strip_prefix("library/") { (None, r.to_string()) } else if p == "library" { (None, String::new()) }
        else if let Some(r) = p.strip_prefix("games/") { let (g, r) = r.split_once('/').unwrap_or((r, "")); (Some(g.to_string()), r.to_string()) }
        else { (Some(game.ok_or("say which `game` the path belongs to")?.to_string()), p.to_string()) };
    if rest.split('/').any(|s| s == ".." || s.starts_with('.') && !s.is_empty()) || rest.starts_with('/') || rest.contains(':') { return Err(format!("{path}: only paths inside the game's folder, such as \"models/tree.luau\"")); }
    if let Some(g) = &game && !root.join("games").join(g).is_dir() { return Err(format!("there is no game \"{g}\". Games: {}. `project` action \"new\" makes one", super::games(root).join(", "))); }
    let base = match &game { Some(g) => root.join("games").join(g), None => script::library(root) };
    let mut rel = rest;
    // Ids without extension mean the Luau file, as everywhere else in the engine.
    if !rel.is_empty() && Path::new(&rel).extension().is_none() && !base.join(&rel).is_dir() { rel += ".luau"; }
    Ok(Spot { at: base.join(&rel), game, rel })
}

fn writable(s: &Spot) -> Result<(), String> {
    let Some(_) = s.game else { return Err(format!("library/{} is shared by all games and read-only here. Write \"{}\" to your game instead; it is used in place of the library's. Often `return {{ base = \"...\" }}` is enough", s.rel, s.rel)) };
    let ext = Path::new(&s.rel).extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
    if !TEXT.contains(&ext.as_str()) && !DATA.contains(&ext.as_str()) && ext != "fbx" && ext != "obj" { return Err(format!("{}: files of this kind are not used by the engine", s.rel)); }
    match s.rel.split_once('/') {
        Some((k, _)) if KINDS.contains(&k) => Ok(()),
        None if ["game.luau", "icon.png", "cover.jpg", "README.md", "NOTES.md"].contains(&s.rel.as_str()) => Ok(()),
        _ => Err(format!("{}: the engine looks in {}, and for game.luau beside them", s.rel, KINDS.join(", "))),
    }
}

/// Explains why a text to replace is not in a file, showing the most similar place.
fn missing(rel: &str, have: &str, old: &str) -> String {
    let squeeze = |s: &str| s.split_whitespace().collect::<String>();
    let first = old.lines().map(squeeze).find(|l| !l.is_empty()).unwrap_or_default();
    // Pairs of letters in common say how alike two lines are, wherever the difference is.
    let pairs = |s: &str| -> std::collections::BTreeSet<(char, char)> { s.chars().zip(s.chars().skip(1)).collect() };
    let want = pairs(&first);
    let score = |l: &str| { let l = squeeze(l); if l == first { return 1000; } pairs(&l).intersection(&want).count() * 100 / want.len().max(1) };
    let best = have.lines().enumerate().max_by_key(|(i, l)| (score(l), usize::MAX - i)).filter(|(_, l)| score(l) >= 50);
    let near = best.map_or(String::new(), |(i, _)| {
        let l: Vec<&str> = have.lines().collect();
        format!(" The nearest place is:\n{}", l[i..(i + old.lines().count().clamp(1, 12)).min(l.len())].join("\n"))
    });
    format!("{rel}: `old` is not in the file, character for character. Nothing was changed.{near}")
}

impl Session {
    pub(super) fn files(&mut self, v: serde_json::Value, r: &mut Reply) -> Out {
        let a: A = args(v)?;
        let game = a.game.clone().or_else(|| self.game.clone()).or_else(|| self.only_game());
        let g = game.as_deref();
        let root = self.root.clone();
        let many = || -> Vec<String> { a.paths.clone().unwrap_or_default().into_iter().chain(a.path.clone()).collect() };
        let mut touched: Vec<Spot> = Vec::new();
        match a.action.as_str() {
            "list" => {
                let s = spot(&root, g, a.path.as_deref().unwrap_or(""))?;
                if s.rel.is_empty() && s.game.is_none() { return super::docs::op(&root, json!({"topic": "library"}), r); }
                let mut l = Vec::new();
                super::tree(&s.at, &s.at, &mut l);
                if l.is_empty() { return Err(format!("nothing in {}", a.path.unwrap_or_default())); }
                let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
                for f in l.into_iter().filter(|f| !f.starts_with("baked/")) { let (d, n) = f.rsplit_once('/').map_or(("", f.as_str()), |x| x); by.entry(d.into()).or_default().push(n.trim_end_matches(".luau").into()); }
                for (d, n) in by { r.line(format!("{}{}", if d.is_empty() { String::new() } else { format!("{d}/  ") }, n.join("  "))); }
                return Ok(());
            }
            "read" => {
                let l = many();
                if l.is_empty() { return Err("`path` or `paths` says what to read".into()); }
                for p in &l {
                    let s = spot(&root, g, p)?;
                    let b = std::fs::read(&s.at).map_err(|_| format!("{p}: there is no such file. `list` shows what there is"))?;
                    let Ok(t) = String::from_utf8(b) else { r.line(format!("{p}: not a text file; use `look` with asset \"{}\"", s.rel)); continue };
                    let all = t.lines().count();
                    let (from, n) = (a.from.unwrap_or(1).max(1), a.lines.unwrap_or(1200));
                    if l.len() > 1 || from > 1 || all > n { r.line(format!("--- {} (lines {from} to {} of {all})", s.rel, all.min(from + n - 1))); }
                    r.line(t.lines().skip(from - 1).take(n).collect::<Vec<_>>().join("\n"));
                }
                return Ok(());
            }
            "search" => {
                let q = a.text.ok_or("`text` is what to search for")?.to_lowercase();
                let s = spot(&root, g, a.path.as_deref().unwrap_or(""))?;
                let mut l = Vec::new();
                if s.at.is_file() { l.push(String::new()) } else { super::tree(&s.at, &s.at, &mut l); }
                let mut n = 0;
                for f in l {
                    let at = if f.is_empty() { s.at.clone() } else { s.at.join(&f) };
                    let Ok(t) = std::fs::read_to_string(&at) else { continue };
                    for (i, line) in t.lines().enumerate().filter(|(_, l)| l.to_lowercase().contains(&q)) {
                        n += 1;
                        if n <= 60 { r.line(format!("{}:{}: {}", if f.is_empty() { &s.rel } else { &f }, i + 1, line.trim().chars().take(200).collect::<String>())); }
                    }
                }
                r.line(match n { 0 => "nothing found".into(), 1..=60 => String::new(), _ => format!("... {} more", n - 60) });
                return Ok(());
            }
            "write" => {
                let mut l = a.files.clone().unwrap_or_default();
                if let (Some(p), Some(c)) = (&a.path, &a.content) { l.insert(p.clone(), c.clone()); }
                if l.is_empty() { return Err("`path` and `content`, or `files` = {path: content, ...}, say what to write".into()); }
                // All or nothing: a refused path must not leave half of a set behind.
                let l = l.into_iter().map(|(p, c)| {
                    let s = spot(&root, g, &p)?;
                    writable(&s)?;
                    let b = if a.base64 { use base64::Engine; base64::engine::general_purpose::STANDARD.decode(c.trim()).map_err(|e| format!("{p}: not valid base64: {e}"))? } else { c.into_bytes() };
                    Ok((s, b))
                }).collect::<Result<Vec<_>, String>>()?;
                if let Some(g) = l.iter().find_map(|x| x.0.game.clone()) { history::take(&root, &g, "changed outside"); }
                for (s, b) in l {
                    let new = !s.at.exists();
                    if let Some(d) = s.at.parent() { std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", s.rel))?; }
                    std::fs::write(&s.at, &b).map_err(|e| format!("{}: {e}", s.rel))?;
                    r.line(format!("{} {} ({})", if new { "created" } else { "replaced" }, s.rel, std::str::from_utf8(&b).map_or_else(|_| format!("{} KB", b.len() / 1024), |t| format!("{} lines", t.lines().count()))));
                    touched.push(s);
                }
            }
            "edit" => {
                let s = spot(&root, g, a.path.as_deref().ok_or("`path` says which file to edit")?)?;
                writable(&s)?;
                let mut t = std::fs::read_to_string(&s.at).map_err(|_| format!("{}: there is no such text file", s.rel))?;
                let mut e = a.edits.unwrap_or_default();
                if let (Some(old), Some(new)) = (a.old, a.new) { e.push(Edit { old, new, all: false }); }
                if e.is_empty() { return Err("`old` and `new`, or `edits` = [{old, new, all}], say what to change".into()); }
                let n = e.len();
                for e in e {
                    match t.matches(&e.old).count() {
                        _ if e.old.is_empty() => return Err("`old` is empty. Use `write` for a whole file".into()),
                        0 => return Err(missing(&s.rel, &t, &e.old)),
                        c if c > 1 && !e.all => return Err(format!("{}: `old` occurs {c} times. Take in more of the lines around it, or set `all`. Nothing was changed", s.rel)),
                        _ => t = if e.all { t.replace(&e.old, &e.new) } else { t.replacen(&e.old, &e.new, 1) },
                    }
                }
                history::take(&root, s.game.as_deref().unwrap_or_default(), "changed outside");
                std::fs::write(&s.at, t).map_err(|e| format!("{}: {e}", s.rel))?;
                r.line(format!("changed {}{}", s.rel, if n > 1 { format!(" in {n} places") } else { String::new() }));
                touched.push(s);
            }
            "delete" | "move" => {
                let l = many();
                if l.is_empty() { return Err("`path` says which file".into()); }
                let l = l.iter().map(|p| { let s = spot(&root, g, p)?; writable(&s)?; if s.at.is_file() { Ok(s) } else { Err(format!("{}: there is no such file", s.rel)) } }).collect::<Result<Vec<_>, String>>()?;
                let game = l[0].game.clone().unwrap_or_default();
                history::take(&root, &game, "changed outside");
                if a.action == "move" {
                    let to = spot(&root, g, a.to.as_deref().ok_or("`to` is the new path")?)?;
                    writable(&to)?;
                    if to.at.exists() { return Err(format!("{} exists already", to.rel)); }
                    if let Some(d) = to.at.parent() { let _ = std::fs::create_dir_all(d); }
                    std::fs::rename(&l[0].at, &to.at).map_err(|e| e.to_string())?;
                    r.line(format!("moved {} to {}", l[0].rel, to.rel));
                } else {
                    for s in &l { std::fs::remove_file(&s.at).map_err(|e| format!("{}: {e}", s.rel))?; r.line(format!("deleted {}", s.rel)); }
                    r.line("`project` action \"history\" can bring it back");
                }
                history::take(&root, &game, &a.action);
                return Ok(());
            }
            k => return Err(format!("unknown action \"{k}\". Use write, edit, read, list, search, delete or move")),
        }
        let Some(game) = touched.iter().find_map(|s| s.game.clone()) else { return Ok(()) };
        history::take(&root, &game, &format!("{} by an AI", a.action));
        self.show(&game, &touched, a.look, r);
        Ok(())
    }

    /// Builds what has just been written and shows it.
    fn show(&mut self, game: &str, list: &[Spot], look: bool, r: &mut Reply) {
        let id = |s: &Spot| s.rel.strip_suffix(".luau").unwrap_or(&s.rel).to_string();
        let scene = list.iter().find_map(|s| id(s).strip_prefix("scenes/").filter(|n| !n.ends_with(".edits")).map(String::from));
        // A mistake elsewhere must not hide the asset being worked on, so a failing scene is reported
        // and the look goes on.
        let mut broken = None;
        if let Err(e) = self.open(Some(game.into()), scene, false, r) { broken = Some(e); }
        if let Some(e) = &broken { r.line(format!("ERROR {e}")); r.error = true; }
        let Ok(e) = self.open(Some(game.into()), None, false, r) else { return };
        let (mut seen, mut world) = (Vec::new(), false);
        for s in list {
            let id = id(s);
            let Some((kind, name)) = id.split_once('/') else { world = true; continue };
            if let Some(c) = super::check_code(kind, name) && let Err(m) = script::exec(e.world(), &c, Duration::from_secs(120)) { r.line(format!("ERROR {id}: {m}")); r.error = true; continue; }
            match kind {
                "models" | "materials" | "textures" | "fx" | "post" | "prefabs" | "sounds" => seen.push(id),
                "files" if [".glb", ".gltf", ".fbx", ".obj"].iter().any(|e| s.rel.to_lowercase().ends_with(e)) => seen.push(id),
                "anims" => seen.push(id),
                _ => world = true,
            }
        }
        // Things in the wrong place are easier to tell from numbers than from a picture. This comes before
        // anything has moved.
        if broken.is_none() && list.iter().any(|s| s.rel.starts_with("scenes/") || s.rel.starts_with("prefabs/") || s.rel.starts_with("lib/")) {
            let l = super::place::report(e.world(), 8);
            if !l.is_empty() { r.line("placement (give a thing `floating = true` if it belongs in the air):"); }
            for l in l { r.line(format!("  {l}")); }
        }
        if !look { return; }
        let one = seen.len() == 1;
        let mut small = Vec::new();
        for id in seen.iter().take(12) {
            let a = Look { thumb: !one && !id.starts_with("anims/"), size: if one { None } else { Some([400, 300]) }, frames: if one { None } else { Some(4) }, anim: id.starts_with("anims/").then(|| "droid".into()), ..args(json!({})).unwrap() };
            let mut x = Reply::default();
            match look_asset(e, id, &a, &mut x) {
                Ok(()) if one => { r.line(&x.text); r.images.append(&mut x.images); }
                Ok(()) => if let Some(i) = x.images.first().and_then(|b| image::load_from_memory(b).ok()) { small.push((id.clone(), i.to_rgba8())); },
                Err(m) if id.starts_with("anims/") => r.line(format!("{id} loads. It does not fit the droid ({}); see it with `look` asset \"{id}\" and `anim` set to a model with its bones", m.lines().next().unwrap_or_default())),
                Err(m) => { r.line(format!("ERROR {id}: {m}")); r.error = true; }
            }
        }
        if !small.is_empty() { r.sheet(small); }
        if world && broken.is_none() {
            for _ in 0..20 { e.frame(TICK); }
            let k = settle(e, false);
            match e.capture(bevy::math::uvec2(960, 540), k) { Ok(i) => { r.line(format!("the scene {} after a third of a second: {}", script::exec(e.world(), "world.scene()", Duration::from_secs(1)).unwrap_or_default(), super::marks::light(&i))); r.images.push(sheet::encode(i)); } Err(m) => r.line(format!("ERROR {m}")) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_stay_inside() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("games/a/models")).unwrap();
        std::fs::create_dir_all(d.path().join("library/models")).unwrap();
        let ok = |p: &str| spot(d.path(), Some("a"), p).and_then(|s| writable(&s).map(|_| s.rel));
        assert_eq!(ok("models/tree").unwrap(), "models/tree.luau");
        assert_eq!(ok("games/a/models/tree.luau").unwrap(), "models/tree.luau");
        for bad in ["../x.luau", "models/../../x.luau", "/etc/passwd", "C:/x.luau", ".ultra/x.json", "models/x.exe", "other/x.luau", "library/models/x", "games/b/models/x"] { assert!(ok(bad).is_err(), "{bad}"); }
    }

    #[test]
    fn a_wrong_edit_shows_the_nearest_place() {
        let m = missing("a.luau", "one\n\tlocal x = 1\n\treturn x\n", "local x = 1\nreturn y");
        assert!(m.contains("\tlocal x = 1\n\treturn x"), "{m}");
    }
}
