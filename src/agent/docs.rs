//! The manual, served in small pieces so an agent only reads what it needs.
use super::Reply;
use serde_json::Value;
use std::path::Path;

pub fn topics(root: &Path) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::fs::read_dir(root.join("docs")).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "md")).filter_map(|e| Some((e.path().file_stem()?.to_string_lossy().into_owned(), std::fs::read_to_string(e.path()).ok()?))).collect();
    v.push(("library".into(), library(root)));
    v.sort();
    v
}

/// The catalogue of the shared library, read from the files themselves: the first comment says what
/// something is, `uniforms` or `params` what can be changed about it.
fn library(root: &Path) -> String {
    let mut out = String::from("# Library\n\nReady-made assets for every game. Use them by name; `look` with asset `\"fx/*\"` or `\"materials/ice, materials/lava\"` shows several side by side.\n\nChange one object with `set = { tint = \"#ff0000\" }` in `spawn` or `e:set(\"tint\", ...)`. Make a named variant with a file such as `materials/acid.luau`: `return { base = \"lava\", uniforms = { hot = \"#7dff3a\" } }` (also for fx, post, textures, sounds and prefabs). Values in braces are the ones to change, with their defaults.\n");
    for (kind, title) in [("materials", "Materials"), ("fx", "Effects: world.fx(name, { pos, dir, scale, uniforms })"), ("feel", "Game feel: world.feel(name, { at, entity, dir, power, text })"), ("post", "Screen filters: world.post(name), world.postSet(name, key, value), world.post(name, nil)"), ("models", "Models"), ("textures", "Textures"), ("anims", "Animations"), ("sounds", "Sounds"), ("lib", "Shared code: require(name)")] {
        let mut names: Vec<_> = std::fs::read_dir(root.join("library").join(kind)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "luau")).collect();
        names.sort();
        out += &format!("\n## {title}\n");
        for f in names {
            let src = std::fs::read_to_string(&f).unwrap_or_default();
            let about: Vec<&str> = src.lines().take_while(|l| l.starts_with("--")).map(|l| l.trim_start_matches('-').trim()).collect();
            // Every distinct value, wherever in the file its table is.
            let mut knobs: Vec<String> = Vec::new();
            for key in ["uniforms = {", "params = {"] {
                for (i, _) in src.match_indices(key) {
                    let rest = &src[i + key.len()..];
                    let mut depth = 1;
                    let end = rest.char_indices().find(|(_, c)| { match c { '{' | '(' => depth += 1, '}' | ')' => depth -= 1, _ => {} } depth == 0 }).map_or(0, |e| e.0);
                    let k = rest[..end].trim().to_string();
                    if !k.is_empty() && !knobs.contains(&k) { knobs.push(k); }
                }
            }
            let knobs = if knobs.is_empty() { String::new() } else { format!(" `{{ {} }}`", knobs.join(" | ")) };
            out += &format!("- `{}`: {}{knobs}\n", f.file_stem().unwrap_or_default().to_string_lossy(), about.join(" "));
        }
    }
    out
}

pub fn op(root: &Path, a: Value, r: &mut Reply) -> Result<(), String> {
    let t = topics(root);
    if let Some(name) = a["topic"].as_str() {
        let (name, section) = name.split_once('#').map_or((name, None), |(a, b)| (a, Some(b)));
        let Some((_, body)) = t.iter().find(|x| x.0 == name) else { return Err(format!("no topic \"{name}\". Topics: {}", t.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(", "))) };
        match section {
            None => r.line(body.trim()),
            Some(s) => {
                let parts = sections(body);
                match parts.iter().find(|p| p.0.to_lowercase().contains(&s.to_lowercase())) { Some(p) => r.line(p.1.trim()), None => return Err(format!("{name} has no section \"{s}\". Sections: {}", parts.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(", "))) }
            }
        }
        return Ok(());
    }
    if let Some(q) = a["search"].as_str() {
        let words: Vec<String> = q.to_lowercase().split_whitespace().map(String::from).collect();
        let mut hits: Vec<(usize, String)> = Vec::new();
        for (name, body) in &t {
            for (h, text) in sections(body) {
                let (l, hl) = (text.to_lowercase(), h.to_lowercase());
                let score: usize = words.iter().map(|w| l.matches(w.as_str()).count().min(5) + if hl.contains(w.as_str()) { 8 } else { 0 }).sum();
                if words.iter().all(|w| l.contains(w.as_str())) { hits.push((score, format!("## {name}#{h}\n{}", text.trim()))); }
            }
        }
        hits.sort_by(|a, b| b.0.cmp(&a.0));
        if hits.is_empty() { return Err(format!("nothing about \"{q}\". Topics: {}", t.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(", "))); }
        let mut len = 0;
        for (_, h) in hits { len += h.len(); if len > 12_000 && !r.text.is_empty() { break; } r.line(h); }
        return Ok(());
    }
    for (n, b) in &t {
        let first = b.lines().find(|l| !l.starts_with('#') && !l.trim().is_empty()).unwrap_or("");
        r.line(format!("{n}: {first}"));
    }
    Ok(())
}

fn sections(body: &str) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = vec![("intro".into(), String::new())];
    let mut code = false;
    for l in body.lines() {
        if l.starts_with("```") { code = !code; }
        if !code && l.starts_with("## ") { v.push((l[3..].trim().into(), String::new())); }
        let s = &mut v.last_mut().unwrap().1;
        s.push_str(l);
        s.push('\n');
    }
    v
}
