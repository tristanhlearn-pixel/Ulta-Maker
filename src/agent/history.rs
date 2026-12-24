//! Every state a game's files have been in, so that no change by an AI or a person is ever final.
//! Kept in `.ultra/history/<game>`: a log with one line per state, and each file's contents once.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::Hasher;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const KEEP: usize = 300;
const BIGGEST: u64 = 64 << 20;

#[derive(Serialize, Deserialize, Clone)]
struct State {
    id: u32,
    time: u64,
    note: String,
    files: BTreeMap<String, String>,
}

fn dir(root: &Path, game: &str) -> PathBuf {
    root.join(".ultra/history").join(game)
}

fn hash(b: &[u8]) -> String {
    let mut h = std::hash::DefaultHasher::new();
    h.write(b);
    format!("{:016x}{:x}", h.finish(), b.len())
}

/// Contents by path as they are now, storing any that are new.
fn scan(root: &Path, game: &str) -> std::io::Result<BTreeMap<String, String>> {
    static SEEN: Mutex<Option<HashMap<PathBuf, (SystemTime, u64, String)>>> = Mutex::new(None);
    let base = root.join("games").join(game);
    let store = dir(root, game).join("objects");
    std::fs::create_dir_all(&store)?;
    let mut list = Vec::new();
    super::tree(&base, &base, &mut list);
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let seen = seen.get_or_insert_default();
    let mut out = BTreeMap::new();
    for f in list {
        if f.split('/').any(|p| p.starts_with('.') || p == "baked") { continue; }
        let p = base.join(&f);
        let Ok(m) = p.metadata() else { continue };
        if m.len() > BIGGEST { continue; }
        let t = m.modified().unwrap_or(UNIX_EPOCH);
        let id = match seen.get(&p) {
            Some((a, b, h)) if *a == t && *b == m.len() && store.join(h).is_file() => h.clone(),
            _ => {
                let b = std::fs::read(&p)?;
                let h = hash(&b);
                let at = store.join(&h);
                if !at.is_file() {
                    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
                    z.write_all(&b)?;
                    std::fs::write(at, z.finish()?)?;
                }
                seen.insert(p, (t, m.len(), h.clone()));
                h
            }
        };
        out.insert(f, id);
    }
    Ok(out)
}

fn read(root: &Path, game: &str) -> Vec<State> {
    std::fs::read_to_string(dir(root, game).join("log.jsonl")).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

/// Remembers the present state. Does nothing when nothing changed since the last one.
pub fn take(root: &Path, game: &str, note: &str) {
    let _ = try_take(root, game, note);
}

fn try_take(root: &Path, game: &str, note: &str) -> std::io::Result<()> {
    if !root.join("games").join(game).is_dir() { return Ok(()); }
    let files = scan(root, game)?;
    let mut log = read(root, game);
    if log.last().is_some_and(|s| s.files == files) { return Ok(()); }
    let s = State { id: log.last().map_or(1, |s| s.id + 1), time: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()), note: note.into(), files };
    let f = dir(root, game).join("log.jsonl");
    let line = |s: &State| serde_json::to_string(s).unwrap() + "\n";
    std::fs::File::options().create(true).append(true).open(&f)?.write_all(line(&s).as_bytes())?;
    log.push(s);
    // Trimmed now and then rather than every time.
    if log.len() > KEEP + 100 {
        let keep = &log[log.len() - KEEP..];
        std::fs::write(&f, keep.iter().map(line).collect::<String>())?;
        let used: BTreeSet<&String> = keep.iter().flat_map(|s| s.files.values()).collect();
        for o in std::fs::read_dir(dir(root, game).join("objects"))?.flatten() {
            if !used.contains(&o.file_name().to_string_lossy().into_owned()) { let _ = std::fs::remove_file(o.path()); }
        }
    }
    Ok(())
}

fn differences(a: &BTreeMap<String, String>, b: &BTreeMap<String, String>) -> Vec<String> {
    let mut v = Vec::new();
    for (k, h) in b { match a.get(k) { None => v.push(format!("+{k}")), Some(o) if o != h => v.push(format!("~{k}")), _ => {} } }
    v.extend(a.keys().filter(|k| !b.contains_key(*k)).map(|k| format!("-{k}")));
    v
}

fn ago(t: u64) -> String {
    let s = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()).saturating_sub(t);
    match s { 0..60 => "just now".into(), 60..3600 => format!("{} min ago", s / 60), 3600..86400 => format!("{} h ago", s / 3600), _ => format!("{} days ago", s / 86400) }
}

/// The latest states, newest first: number, age, what changed and why.
pub fn list(root: &Path, game: &str, most: usize) -> Vec<(u32, String)> {
    let log = read(root, game);
    let none = BTreeMap::new();
    (0..log.len()).rev().take(most).map(|i| {
        let d = differences(if i == 0 { &none } else { &log[i - 1].files }, &log[i].files);
        let what = if i == 0 { format!("{} files", d.len()) } else if d.len() > 6 { format!("{} and {} more", d[..6].join(" "), d.len() - 6) } else { d.join(" ") };
        (log[i].id, format!("{}, {}: {what}", ago(log[i].time), log[i].note))
    }).collect()
}

/// Puts the game, or one file or folder of it, back to an earlier state. The present state is remembered first.
pub fn restore(root: &Path, game: &str, id: u32, only: Option<&str>) -> Result<Vec<String>, String> {
    take(root, game, "before going back");
    let log = read(root, game);
    let s = log.iter().find(|s| s.id == id).ok_or_else(|| format!("there is no state {id}; `history` lists them"))?;
    let now = &log.last().unwrap().files;
    let base = root.join("games").join(game);
    let wanted = |f: &str| only.is_none_or(|o| f == o || f.strip_suffix(".luau") == Some(o) || f.starts_with(&format!("{}/", o.trim_end_matches('/'))));
    let list: Vec<String> = differences(now, &s.files).into_iter().filter(|d| wanted(&d[1..])).collect();
    for d in &list {
        let (how, f) = d.split_at(1);
        let at = base.join(f);
        if how == "-" { std::fs::remove_file(&at).map_err(|e| format!("{f}: {e}"))?; continue; }
        let z = std::fs::read(dir(root, game).join("objects").join(&s.files[f])).map_err(|e| format!("{f}: {e}"))?;
        let mut b = Vec::new();
        flate2::read::ZlibDecoder::new(&z[..]).read_to_end(&mut b).map_err(|e| format!("{f}: {e}"))?;
        if let Some(p) = at.parent() { let _ = std::fs::create_dir_all(p); }
        std::fs::write(&at, b).map_err(|e| format!("{f}: {e}"))?;
    }
    take(root, game, &format!("back to {id}"));
    Ok(list)
}

/// The contents a file had in an earlier state.
pub fn old(root: &Path, game: &str, id: u32, file: &str) -> Option<String> {
    let s = read(root, game).into_iter().find(|s| s.id == id)?;
    let mut t = String::new();
    flate2::read::ZlibDecoder::new(&std::fs::read(dir(root, game).join("objects").join(s.files.get(file)?)).ok()?[..]).read_to_string(&mut t).ok()?;
    Some(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_state_can_be_brought_back() {
        let d = tempfile::tempdir().unwrap();
        let g = d.path().join("games/a");
        std::fs::create_dir_all(g.join("models")).unwrap();
        let put = |f: &str, t: &str| std::fs::write(g.join(f), t).unwrap();
        put("game.luau", "one"); put("models/x.luau", "x1");
        take(d.path(), "a", "start");
        put("models/x.luau", "x2, longer"); put("models/y.luau", "y");
        take(d.path(), "a", "work");
        take(d.path(), "a", "nothing new");
        let l = list(d.path(), "a", 9);
        assert_eq!(l.len(), 2);
        assert!(l[0].1.contains("~models/x.luau") && l[0].1.contains("+models/y.luau"));
        assert_eq!(restore(d.path(), "a", 1, Some("models/x")).unwrap(), ["~models/x.luau"]);
        assert!(g.join("models/y.luau").is_file());
        restore(d.path(), "a", 1, None).unwrap();
        assert_eq!(std::fs::read_to_string(g.join("models/x.luau")).unwrap(), "x1");
        assert!(!g.join("models/y.luau").exists());
        // Going back can itself be taken back.
        restore(d.path(), "a", 2, None).unwrap();
        assert_eq!(std::fs::read_to_string(g.join("models/y.luau")).unwrap(), "y");
        assert_eq!(old(d.path(), "a", 1, "models/x.luau").as_deref(), Some("x1"));
    }
}
