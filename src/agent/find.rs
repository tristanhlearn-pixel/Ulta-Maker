//! Finds and fetches free assets: Poly Haven's models, surfaces and skies, all CC0 (free for any use, no
//! credit needed). They arrive as files of the game, ready to use, with a note of where they are from.
use super::{Out, Reply};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

const KINDS: [(&str, &str); 3] = [("hdris", "sky"), ("textures", "surface"), ("models", "model")];

#[derive(Clone)]
pub struct Found {
    pub id: String,
    pub name: String,
    pub kind: &'static str,
    /// Metres: a model's width, height and depth, or how much a surface covers.
    pub size: Option<[f32; 3]>,
    pub tags: Vec<String>,
    pub by: Vec<String>,
    pub picture: String,
}

fn base() -> String {
    // Tests answer from a stand-in on this computer.
    std::env::var("ULTRA_POLYHAVEN").unwrap_or("https://api.polyhaven.com".into())
}

/// Only addresses of the one library asked for, whatever an answer may contain.
fn trusted(url: &str) -> bool {
    if let Ok(b) = std::env::var("ULTRA_POLYHAVEN") { return url.starts_with(&b); }
    url.strip_prefix("https://").and_then(|r| r.split('/').next()).is_some_and(|h| ["polyhaven.com", "polyhaven.org"].iter().any(|d| h == *d || h.strip_suffix(d).is_some_and(|p| p.ends_with('.'))))
}

/// Every system the engine runs on comes with curl, which also knows the system's proxy and certificates.
fn fetch(url: &str, to: &Path, seconds: u32) -> Result<(), String> {
    if !trusted(url) { return Err(format!("{url} is not an address of Poly Haven")); }
    let o = Command::new("curl").args(["-fsSL", "--max-redirs", "3", "--max-time", &seconds.to_string(), "--max-filesize", "400000000", "-A", "UltraMaker", "-o"]).arg(to).arg("--").arg(url).stdin(Stdio::null()).output().map_err(|e| format!("could not run curl, which downloads need: {e}"))?;
    if o.status.success() { return Ok(()); }
    let _ = std::fs::remove_file(to);
    let why = String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or("no answer").to_string();
    Err(format!("Poly Haven could not be reached ({why}). It needs the internet, and api.polyhaven.com and dl.polyhaven.org must not be blocked"))
}

fn ask(root: &Path, path: &str, keep: Duration) -> Result<Value, String> {
    let dir = root.join(".ultra/polyhaven");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let f = dir.join(format!("{}.json", path.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect::<String>()));
    let fresh = f.metadata().and_then(|m| m.modified()).is_ok_and(|t| SystemTime::now().duration_since(t).unwrap_or_default() < keep);
    let read = |f: &Path| std::fs::read(f).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    if fresh && let Some(v) = read(&f) { return Ok(v); }
    let new = f.with_extension("new");
    match fetch(&format!("{}/{path}", base()), &new, 60) {
        Ok(()) => { let v = read(&new).ok_or("Poly Haven sent something that cannot be read")?; let _ = std::fs::rename(&new, &f); Ok(v) }
        // An old list is better than none.
        Err(e) => read(&f).ok_or(e),
    }
}

fn valid(id: &str) -> bool {
    !id.is_empty() && id.len() < 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn list(root: &Path, t: &str) -> Result<Vec<Found>, String> {
    let kind = KINDS.iter().find(|k| k.0 == t).unwrap().1;
    let v = ask(root, &format!("assets?t={t}"), Duration::from_secs(86400 * 3))?;
    let words = |v: &Value| v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>();
    Ok(v.as_object().into_iter().flatten().filter(|(id, _)| valid(id)).map(|(id, a)| {
        let d: Vec<f32> = a["dimensions"].as_array().into_iter().flatten().filter_map(|x| x.as_f64()).map(|x| x as f32 / 1000.0).collect();
        // Blender's Z is up; here it is Y.
        let size = match d[..] { [w, h] => Some([w, h, 0.0]), [x, y, z] => Some([x, z, y]), _ => None };
        let mut tags = words(&a["tags"]);
        tags.extend(words(&a["categories"]));
        if let Some(c) = a["category"].as_str() { tags.push(c.into()); }
        let by = match &a["authors"] { Value::Object(m) => m.keys().cloned().collect(), v => words(v) };
        Found { id: id.clone(), name: a["name"].as_str().unwrap_or(id).into(), kind, size, tags, by, picture: a["thumbnail_url"].as_str().unwrap_or("").into() }
    }).collect())
}

/// The best matches, best first. `kind` is `model`, `surface`, `sky` or empty for all.
pub fn search(root: &Path, text: &str, kind: &str, limit: usize) -> Result<Vec<Found>, String> {
    let kinds: Vec<&str> = KINDS.iter().filter(|k| kind.is_empty() || k.1 == kind).map(|k| k.0).collect();
    if kinds.is_empty() { return Err(format!("unknown kind \"{kind}\". Use model, surface or sky")); }
    let want: Vec<String> = text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1).map(|w| w.trim_end_matches('s').to_string()).collect();
    let mut out: Vec<(f32, Found)> = Vec::new();
    for t in kinds {
        for f in list(root, t)? {
            let name = format!("{} {}", f.name, f.id).to_lowercase();
            let tags = f.tags.join(" ").to_lowercase();
            let score: f32 = want.iter().map(|w| if name.split(|c: char| !c.is_alphanumeric()).any(|n| n.trim_end_matches('s') == w) { 3.0 } else if name.contains(w.as_str()) { 2.0 } else if tags.contains(w.as_str()) { 1.0 } else { 0.0 }).sum();
            // Every word has to fit somewhere, unless nothing fits them all.
            let all = want.iter().all(|w| name.contains(w.as_str()) || tags.contains(w.as_str()));
            if score > 0.0 || want.is_empty() { out.push((score + if all { 10.0 } else { 0.0 }, f)); }
        }
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
    if out.first().is_some_and(|f| f.0 >= 10.0) { out.retain(|f| f.0 >= 10.0); }
    Ok(out.into_iter().take(limit).map(|x| x.1).collect())
}

pub fn describe(f: &Found) -> String {
    let size = match (f.kind, f.size) { ("model", Some([x, y, z])) => format!(", {x:.2} x {y:.2} x {z:.2} m"), ("surface", Some([x, ..])) => format!(", covers {x:.1} m"), _ => String::new() };
    format!("{} ({}{size}): {}", f.id, f.kind, f.name)
}

/// One file with its address and checksum, as `/files` lists them.
fn pick<'a>(v: &'a Value, map: &str, res: &str, format: &str) -> Option<&'a Value> {
    let m = v.get(map)?.as_object()?;
    let by = m.get(res).or_else(|| { let mut l: Vec<(&String, &Value)> = m.iter().collect(); l.sort_by_key(|x| x.0.trim_end_matches('k').parse::<u32>().unwrap_or(99)); l.first().map(|x| x.1) })?;
    by.get(format)
}

fn save(info: &Value, to: &Path) -> Result<u64, String> {
    let url = info["url"].as_str().ok_or("Poly Haven's answer lacks an address")?;
    if let Some(d) = to.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    let part = to.with_extension("part");
    fetch(url, &part, 600)?;
    let n = part.metadata().map(|m| m.len()).unwrap_or(0);
    if info["size"].as_u64().is_some_and(|s| s != n) { let _ = std::fs::remove_file(&part); return Err(format!("{url}: only {n} bytes arrived, try again")); }
    std::fs::rename(&part, to).map_err(|e| e.to_string())?;
    Ok(n)
}

/// Fetches one asset into a game and writes the small files that make it usable by its name.
pub fn get(root: &Path, game: &Path, id: &str, res: &str, say: &mut dyn FnMut(String)) -> Result<Vec<String>, String> {
    if !valid(id) { return Err(format!("\"{id}\" is not a name from `find`")); }
    if !["1k", "2k", "4k"].contains(&res) { return Err("`size` is \"1k\" (right for most things), \"2k\" or \"4k\"".into()); }
    let mut about = None;
    for (t, _) in KINDS { if let Some(f) = list(root, t)?.into_iter().find(|f| f.id == id) { about = Some(f); break; } }
    let Some(f) = about else { return Err(format!("Poly Haven has nothing called \"{id}\". Look with action \"find\" first")) };
    let v = ask(root, &format!("files/{id}"), Duration::from_secs(3600))?;
    let dir = game.join("files").join(id);
    let mut bytes = 0;
    let mut wrote = Vec::new();
    let mut write = |rel: String, text: String| -> Result<(), String> {
        let p = game.join(&rel);
        std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
        // Somebody may have adjusted it since.
        if !p.exists() { std::fs::write(&p, text).map_err(|e| e.to_string())?; wrote.push(rel); }
        Ok(())
    };
    match f.kind {
        "model" => {
            let g = pick(&v, "gltf", res, "gltf").ok_or("this model is not offered as glTF")?;
            let name = g["url"].as_str().and_then(|u| u.rsplit('/').next()).filter(|n| valid(&n.replace('.', ""))).unwrap_or("model.gltf").to_string();
            say(format!("fetching {name}"));
            bytes += save(g, &dir.join(&name))?;
            for (rel, i) in g["include"].as_object().cloned().unwrap_or(Map::new()) {
                if rel.starts_with('/') || rel.contains("..") || rel.contains('\\') || rel.contains(':') { return Err(format!("refused a file with the name {rel}")); }
                say(format!("fetching {rel}"));
                bytes += save(&i, &dir.join(&rel))?;
            }
            write(format!("models/{id}.luau"), format!("-- {} by {}, from Poly Haven, CC0.\nreturn {{ file = \"files/{id}/{name}\" }}\n", f.name, f.by.join(", ")))?;
        }
        "surface" => {
            let mut maps = Vec::new();
            for (map, field) in [("Diffuse", "albedo"), ("nor_gl", "normal"), ("arm", "orm")] {
                // Some call the colour by another name.
                let key = if v.get(map).is_some() { map.to_string() } else if map == "Diffuse" { v.as_object().into_iter().flatten().map(|x| x.0.clone()).find(|k| k.to_lowercase().starts_with("col") || k.to_lowercase().starts_with("diff")).unwrap_or_default() } else { continue };
                let Some(i) = pick(&v, &key, res, "jpg").or_else(|| pick(&v, &key, res, "png")) else { continue };
                let ext = if i["url"].as_str().is_some_and(|u| u.ends_with(".png")) { "png" } else { "jpg" };
                say(format!("fetching {field}"));
                bytes += save(i, &dir.join(format!("{field}.{ext}")))?;
                maps.push(format!("{field} = \"files/{id}/{field}.{ext}\""));
            }
            if !maps.iter().any(|m| m.starts_with("albedo")) { return Err("this surface has no colour map in a format the engine reads".into()); }
            let size = f.size.map_or(2.0, |s| s[0].max(0.1));
            write(format!("textures/{id}.luau"), format!("-- {} by {}, from Poly Haven, CC0.\nreturn {{ {} }}\n", f.name, f.by.join(", "), maps.join(", ")))?;
            write(format!("materials/{id}.luau"), format!("-- Covers {size} m, as photographed.\nreturn {{ texture = \"{id}\", size = {size}, rough = 1, untile = 0.4 }}\n"))?;
        }
        _ => {
            let i = pick(&v, "hdri", res, "hdr").ok_or("this sky is not offered as .hdr")?;
            say("fetching the sky".into());
            bytes += save(i, &dir.join(format!("{id}.hdr")))?;
        }
    }
    let credits = game.join("files/CREDITS.txt");
    let mut t = std::fs::read_to_string(&credits).unwrap_or("Where the files here are from. CC0 means free for any use; naming the maker is not required.\n".into());
    let line = format!("{id}: \"{}\" by {}, CC0, https://polyhaven.com/a/{id}", f.name, f.by.join(", "));
    if !t.contains(&line) { t += &format!("{line}\n"); std::fs::write(&credits, t).map_err(|e| e.to_string())?; }
    let mut out = vec![format!("{} by {}, {:.1} MB, free for any use (CC0)", f.name, f.by.join(", "), bytes as f32 / 1e6)];
    if !wrote.is_empty() { out.push(format!("wrote {}", wrote.join(", "))); }
    out.push(match f.kind {
        "model" => format!("use it as model = \"{id}\"{}", f.size.map_or(String::new(), |[x, y, z]| format!("; it is {x:.2} x {y:.2} x {z:.2} m"))),
        "surface" => format!("use it as material = \"{id}\""),
        _ => format!("use it as env = {{ sky = \"files/{id}/{id}.hdr\" }}. The sun is put where the picture shows it; `skyTurn` turns both, `skyBright` sets the strength"),
    });
    Ok(out)
}

pub fn op(root: &Path, action: &str, game: Option<PathBuf>, text: Option<String>, kind: Option<String>, id: Option<String>, size: Option<String>, r: &mut Reply) -> Out {
    if action == "find" {
        let l = search(root, text.as_deref().unwrap_or(""), kind.as_deref().unwrap_or(""), 16)?;
        if l.is_empty() { r.line("nothing found. Try one plain word, such as \"rock\", \"brick\", \"chair\" or \"sunset\""); return Ok(()); }
        for f in &l { r.line(describe(f)); }
        r.line("From Poly Haven, free for any use (CC0). `project` action \"get\" with an `id` puts one into the game");
        // Small pictures make choosing easier; without them the list still serves.
        let dir = root.join(".ultra/polyhaven");
        let shots: Vec<(String, image::RgbaImage)> = l.iter().take(12).filter_map(|f| thumbnail(&dir, f).map(|i| (f.id.clone(), i))).collect();
        if !shots.is_empty() { r.images.push(super::sheet::encode(super::sheet::compose(shots))); }
        return Ok(());
    }
    let game = game.ok_or("say which `game` it is for")?;
    let id = id.ok_or("`id` is a name from `find`")?;
    for l in get(root, &game, &id, size.as_deref().unwrap_or("1k"), &mut |_| {})? { r.line(l); }
    Ok(())
}

pub fn thumbnail(dir: &Path, f: &Found) -> Option<image::RgbaImage> {
    let p = dir.join(format!("{}.thumb", f.id));
    if !p.is_file() { let u = f.picture.split('?').next()?; fetch(&format!("{u}?width=256&height=256&format=png"), &p, 15).ok()?; }
    let i = image::load_from_memory(&std::fs::read(&p).ok()?).ok()?;
    let i = i.resize(256, 192, image::imageops::FilterType::Triangle).to_rgba8();
    // Models come on a clear background.
    let mut out = image::RgbaImage::from_pixel(256, 192, image::Rgba([52, 54, 60, 255]));
    image::imageops::overlay(&mut out, &i, (256 - i.width() as i64) / 2, (192 - i.height() as i64) / 2);
    Some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_poly_haven_is_asked() {
        if std::env::var_os("ULTRA_POLYHAVEN").is_some() { return; }
        for ok in ["https://api.polyhaven.com/files/x", "https://dl.polyhaven.org/file/x.jpg"] { assert!(super::trusted(ok), "{ok}"); }
        for bad in ["http://api.polyhaven.com/x", "https://polyhaven.com.evil.net/x", "https://evilpolyhaven.com/x", "file:///etc/passwd", "https://evil.net/polyhaven.com"] { assert!(!super::trusted(bad), "{bad}"); }
    }
}
