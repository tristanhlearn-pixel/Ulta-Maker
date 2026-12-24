//! Turns Lua's bare complaints, such as "attempt to call a nil value", into what the author needs to
//! know: which name does not exist, and which one was probably meant.
use mlua::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    /// Text of every chunk that was run, by the name errors give it.
    static SOURCES: RefCell<HashMap<String, String>> = RefCell::default();
    /// What each global table offers.
    static NAMES: RefCell<HashMap<String, Vec<String>>> = RefCell::default();
}

pub fn remember(chunk: &str, src: &str) {
    SOURCES.with_borrow_mut(|s| s.insert(chunk.trim_start_matches('=').into(), src.into()));
}

/// Notes the names scripts can use, once the prelude has set everything up.
pub fn learn(lua: &Lua, entity: &LuaTable) -> LuaResult<()> {
    let mut all = HashMap::new();
    let keys = |t: &LuaTable| -> Vec<String> { t.pairs::<LuaValue, LuaValue>().flatten().filter_map(|(k, v)| k.as_string().map(|k| (k.to_string_lossy(), v))).filter(|(k, v)| !k.starts_with('_') && matches!(v, LuaValue::Function(_))).map(|x| x.0).collect() };
    let mut top = Vec::new();
    for p in lua.globals().pairs::<LuaValue, LuaValue>() {
        let (k, v) = p?;
        let Some(k) = k.as_string().map(|k| k.to_string_lossy()) else { continue };
        if k.starts_with('_') { continue; }
        if let LuaValue::Table(t) = &v { all.insert(k.clone(), keys(t)); }
        top.push(k);
    }
    all.insert(String::new(), top);
    // Methods of the engine's own values are read from where they are defined.
    let src = include_str!("geo_api.rs");
    for (name, ty) in [("a mesh (geo)", "G"), ("a polygon shape (poly)", "P"), ("a sculpture (sdf)", "S")] {
        let Some(at) = src.find(&format!("impl LuaUserData for {ty} {{")) else { continue };
        let body = &src[at..src[at + 4..].find("\nimpl ").map_or(src.len(), |e| at + 4 + e)];
        let mut v: Vec<String> = Vec::new();
        for m in ["ch!(\"", "op!(\"", "add_method(\"", "add_function(\"", "add_method_mut(\""] { v.extend(body.split(m).skip(1).filter_map(|r| r.split('"').next()).map(String::from)); }
        all.insert(name.into(), v);
    }
    all.insert("an entity".into(), keys(entity));
    all.insert("a vector".into(), ["length", "unit", "dot", "cross", "dist", "lerp", "flat", "withY", "yaw", "angle"].map(String::from).to_vec());
    NAMES.set(all);
    Ok(())
}

fn near<'a>(k: &str, list: impl Iterator<Item = &'a String>) -> Option<(usize, &'a String)> {
    list.map(|c| (super::opts::distance(&k.to_lowercase(), &c.to_lowercase()), c)).filter(|(d, c)| *d <= 2.max(k.len() / 3) || c.len() > 3 && k.len() > 3 && (c.contains(k) || k.contains(c.as_str()))).min_by_key(|x| x.0)
}

/// `a.b(` and `a:b(` in a line, as (a, b).
fn calls(line: &str) -> Vec<(String, String)> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = Vec::new();
    for (i, _) in line.match_indices(['(', '{', '"']) {
        let head = line[..i].trim_end();
        let name: String = head.chars().rev().take_while(|c| word(*c)).collect::<Vec<_>>().into_iter().rev().collect();
        if name.is_empty() { continue; }
        let rest = &head[..head.len() - name.len()];
        let owner = rest.strip_suffix(['.', ':']).map_or(String::new(), |r| { let n = r.chars().rev().take_while(|c| word(*c)).count(); let o: String = r.chars().skip(r.chars().count() - n).collect(); if o.is_empty() { "?".into() } else { o } });
        out.push((owner, name));
    }
    out
}

/// Calls of something in the manual that show its arguments.
fn usage(name: &str) -> Option<String> {
    let pages = [include_str!("../../docs/models.md"), include_str!("../../docs/world.md"), include_str!("../../docs/physics.md"), include_str!("../../docs/animation.md"), include_str!("../../docs/controls.md"), include_str!("../../docs/ai.md"), include_str!("../../docs/ui.md")];
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut found: Vec<String> = Vec::new();
    for p in pages {
        for (i, _) in p.match_indices(&format!("{name}(")) {
            if p[..i].chars().next_back().is_some_and(word) { continue; }
            let r = &p[i..];
            let mut depth = 0;
            let Some((end, _)) = r.char_indices().find(|(_, c)| { match c { '(' => depth += 1, ')' => depth -= 1, _ => {} } depth == 0 && *c == ')' }) else { continue };
            let t = r[..=end].replace('\n', " ");
            if end > name.len() + 1 && end < 160 && !found.contains(&t) && found.len() < 3 { found.push(t); }
        }
    }
    (!found.is_empty()).then(|| found.join("  or  "))
}

/// Adds the likely cause to a message that starts with `file:line:`.
pub fn explain(msg: &str) -> Option<String> {
    let hint = if let Some(r) = msg.split_once("attempt to call missing method '") {
        let (name, of) = r.1.split_once("' of ")?;
        let of = of.split_whitespace().next().unwrap_or_default();
        NAMES.with_borrow(|n| {
            let own = match of { "G" => "a mesh (geo)", "P" => "a polygon shape (poly)", "S" => "a sculpture (sdf)", "vector" => "a vector", _ => "an entity" };
            let have = n.get(own)?;
            let what = if of == "table" { "no such method" } else { own };
            let mut t = if of == "table" { format!("there is no method `{name}`.") } else { format!("{what} has no method `{name}`.") };
            if let Some((_, c)) = near(name, have.iter()) { t += &format!(" Did you mean `{c}`?"); }
            // The right name on the wrong kind of value is as common as a misspelling.
            else if let Some((k, _)) = n.iter().find(|(k, v)| k.contains(' ') && k.as_str() != own && v.iter().any(|x| x == name)) { t += &format!(" Only {k} has it{}", if k.contains("mesh") && of == "P" { "; `:geo()` makes a mesh of a polygon shape" } else if k.contains("mesh") && of == "S" { "; `:geo()` makes a mesh of a sculpture" } else if k.contains("poly") && of == "G" { "; `poly.from(mesh)` makes a polygon shape of a mesh" } else { "" }); }
            if own != "an entity" { let mut v = have.clone(); v.sort(); v.dedup(); t += &format!(" It has: {}", v.join(" ")); }
            Some(t)
        })
    } else if msg.contains("attempt to call a nil value") || msg.contains("attempt to index nil with") {
        let place = msg.split_whitespace().next()?.trim_end_matches(':');
        let (file, line) = place.rsplit_once(':')?;
        let line = SOURCES.with_borrow(|s| s.get(file)?.lines().nth(line.parse::<usize>().ok()?.checked_sub(1)?).map(String::from))?;
        if let Some(k) = msg.split_once("attempt to index nil with '").and_then(|r| r.1.split('\'').next()) {
            let mut found: Vec<String> = Vec::new();
            for sep in [".", ":"] {
                let tail = format!("{sep}{k}");
                for (at, _) in line.match_indices(&tail) {
                    if line[at + tail.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_') { continue; }
                    // The expression before it is what may have turned out to be nil.
                    let head = &line[..at];
                    let mut depth = 0;
                    let start = head.char_indices().rev().take_while(|(_, c)| { match c { ')' | ']' => depth += 1, '(' | '[' => depth -= 1, _ => {} } depth > 0 || (depth == 0 && (c.is_alphanumeric() || "_.:)]\"([".contains(*c))) }).last().map_or(at, |x| x.0);
                    let e = head[start..].to_string();
                    // These are always there.
                    if !e.is_empty() && !["world", "world.camera", "self", "self.entity"].contains(&e.as_str()) && !found.contains(&e) { found.push(e); }
                }
            }
            let why = |e: &str| if e.contains("find(") { " (nothing by that name exists yet)" } else if e.contains("ray(") { " (the ray hit nothing)" } else { "" };
            if found.is_empty() { return None; }
            Some(format!("{} is nil here", found.iter().map(|e| format!("`{e}`{}", why(e))).collect::<Vec<_>>().join(" or ")))
        } else {
            NAMES.with_borrow(|n| calls(&line).into_iter().find_map(|(owner, name)| {
                let have = n.get(&owner)?;
                if have.contains(&name) { return None; }
                if owner.is_empty() && ["if", "and", "or", "not", "function", "return", "while", "until", "elseif", "in", "local"].contains(&name.as_str()) { return None; }
                let full = if owner.is_empty() { name.clone() } else { format!("{owner}.{name}") };
                let near = near(&name, have.iter()).map(|x| x.1);
                // A local that happens to be nil is not a misspelt global.
                if owner.is_empty() && near.is_none() { return None; }
                let mut t = format!("there is no `{full}`.");
                if let Some(c) = near { t += &format!(" Did you mean `{}`?", if owner.is_empty() { c.clone() } else { format!("{owner}.{c}") }); }
                else if ["geo", "sdf", "poly", "noise", "input"].contains(&owner.as_str()) { let mut v = have.clone(); v.sort(); t += &format!(" It has: {}", v.join(" ")); }
                Some(t)
            }))
        }
    } else if let Some(name) = msg.split_once("bad argument #").and_then(|r| r.1.split('`').nth(1)) {
        // How the manual writes it says more than which argument was wrong.
        let name = name.rsplit(['.', ':']).next()?;
        usage(name).map(|u| format!("the manual has: {u}"))
    } else { None };
    hint.map(|h| format!("{msg}\n  {h}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_are_found_in_a_line() {
        assert_eq!(calls("local a = geo.bx(1, vec(2)):bevl(3) f{} require \"x\"").into_iter().map(|(a, b)| format!("{a}/{b}")).collect::<Vec<_>>(), ["geo/bx", "/vec", "?/bevl", "/f", "/require", "/x"]);
    }
}
