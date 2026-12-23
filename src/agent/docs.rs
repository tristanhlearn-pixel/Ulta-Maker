//! The manual, served in small pieces so an agent only reads what it needs.
use super::Reply;
use serde_json::Value;
use std::path::Path;

pub fn topics(root: &Path) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::fs::read_dir(root.join("docs")).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "md")).filter_map(|e| Some((e.path().file_stem()?.to_string_lossy().into_owned(), std::fs::read_to_string(e.path()).ok()?))).collect();
    v.sort();
    v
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
