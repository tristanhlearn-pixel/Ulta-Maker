//! Changes made by hand, kept as data beside a scene in `scenes/<name>.edits.luau`. The file is plain
//! enough for a person or an AI to read, merge or fold into the scene.
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Default, PartialEq)]
pub struct Edits {
    /// Fields per entity; `None` removes it.
    pub change: BTreeMap<String, Option<Map<String, Value>>>,
    pub add: Vec<Map<String, Value>>,
    pub env: Map<String, Value>,
}

/// Vectors travel as `{"vec3": [x, y, z]}`.
pub fn vec3(v: bevy::math::Vec3) -> Value {
    let r = |x: f32| ((x as f64) * 1000.0).round() / 1000.0;
    json!({"vec3": [r(v.x), r(v.y), r(v.z)]})
}

impl Edits {
    pub fn is_empty(&self) -> bool {
        self.change.is_empty() && self.add.is_empty() && self.env.is_empty()
    }

    pub fn set(&mut self, key: &str, field: &str, v: Value) {
        if let Some(i) = key.strip_prefix('+').and_then(|n| n.parse::<usize>().ok()) {
            if let Some(a) = self.add.get_mut(i - 1) { put(a, field, v); }
            return;
        }
        if key.is_empty() { return; }
        put(self.change.entry(key.into()).or_insert_with(|| Some(Map::new())).get_or_insert_with(Map::new), field, v);
    }

    /// Remembers where the scene itself puts an object, by which its changes find it again after the
    /// scene has been rewritten.
    pub fn place(&mut self, key: &str, was: &Value) {
        if key.is_empty() || key.starts_with('+') || !was.is_object() { return; }
        let m = self.change.entry(key.into()).or_insert_with(|| Some(Map::new())).get_or_insert_with(Map::new);
        m.entry("was").or_insert_with(|| was.clone());
    }

    pub fn remove(&mut self, key: &str) {
        if let Some(i) = key.strip_prefix('+').and_then(|n| n.parse::<usize>().ok()) {
            // Keep the place so later keys stay the same until the scene reloads.
            if i <= self.add.len() { self.add.remove(i - 1); }
        } else if !key.is_empty() {
            let was = self.change.get(key).cloned().flatten().and_then(|m| m.get("was").cloned());
            self.change.insert(key.into(), was.map(|w| Map::from_iter([("gone".to_string(), json!(true)), ("was".to_string(), w)])));
        }
    }

    /// The names of what is changed about one object.
    pub fn about(&self, key: &str) -> Vec<String> {
        let mut out = Vec::new();
        for (k, v) in self.change.get(key).cloned().flatten().into_iter().flatten() {
            match (&*k, v) {
                ("was" | "gone", _) => {}
                (_, Value::Object(m)) if !m.contains_key("vec3") => out.extend(m.into_iter().map(|(a, v)| match v { Value::Object(b) if k == "scripts" => b.keys().cloned().collect::<Vec<_>>().join(", "), _ => a })),
                _ => out.push(k),
            }
        }
        out
    }

    /// Moves what is changed about one object into the master it was made from; its place stays its own.
    pub fn to_master(&mut self, key: &str, master: &mut Map<String, Value>) -> bool {
        let Some(Some(m)) = self.change.get_mut(key) else { return false };
        let mine = ["pos", "rot", "name", "was", "gone"];
        let go: Vec<String> = m.keys().filter(|k| !mine.contains(&k.as_str())).cloned().collect();
        for k in &go { let v = m.remove(k).unwrap(); blend(master.entry(k.clone()).or_insert(Value::Null), v); }
        if m.keys().all(|k| k == "was") { self.change.remove(key); }
        !go.is_empty()
    }

    pub fn from_json(v: &Value) -> Edits {
        let mut e = Edits::default();
        for (k, c) in v["change"].as_object().into_iter().flatten() { e.change.insert(k.clone(), c.as_object().cloned()); }
        // An empty Luau table says neither list nor map.
        for a in v["add"].as_array().into_iter().flatten() { if let Some(m) = a.as_object() { e.add.push(m.clone()); } }
        if let Some(m) = v["env"].as_object() { e.env = m.clone(); }
        e
    }

    pub fn to_luau(&self) -> String {
        let mut s = String::from("-- Changes made by hand in the editor, applied while the scene spawns. Safe to edit or merge.\nreturn {\n");
        if !self.env.is_empty() { s += &format!("\tenv = {},\n", luau(&Value::Object(self.env.clone()))); }
        if !self.change.is_empty() {
            s += "\tchange = {\n";
            for (k, c) in &self.change { s += &format!("\t\t[{}] = {},\n", quote(k), c.as_ref().map_or("false".into(), |m| luau(&Value::Object(m.clone())))); }
            s += "\t},\n";
        }
        if !self.add.is_empty() {
            s += "\tadd = {\n";
            for a in &self.add { s += &format!("\t\t{},\n", luau(&Value::Object(a.clone()))); }
            s += "\t},\n";
        }
        s + "}\n"
    }
}

/// Tables are merged, anything else is replaced.
fn blend(old: &mut Value, new: Value) {
    match (old, new) {
        (Value::Object(a), Value::Object(b)) if !b.contains_key("vec3") => for (k, v) in b { blend(a.entry(k).or_insert(Value::Null), v); },
        (a, b) => *a = b,
    }
}

/// `field` may name a part of a nested table: `light.intensity`.
fn put(m: &mut Map<String, Value>, field: &str, v: Value) {
    match field.split_once('.') {
        Some((a, b)) => {
            let e = m.entry(a).or_insert_with(|| json!({}));
            if !e.is_object() { *e = json!({}); }
            put(e.as_object_mut().unwrap(), b, v);
        }
        None => { m.insert(field.into(), v); }
    }
}

pub fn quote(s: &str) -> String {
    // Luau has no \u0000 escapes, but does accept \u{..}.
    let mut o = String::from("\"");
    for c in s.chars() {
        match c { '"' => o += "\\\"", '\\' => o += "\\\\", '\n' => o += "\\n", '\r' => o += "\\r", '\t' => o += "\\t", c if (c as u32) < 32 => o += &format!("\\u{{{:x}}}", c as u32), c => o.push(c) }
    }
    o + "\""
}

const WORDS: [&str; 21] = ["and", "break", "do", "else", "elseif", "end", "false", "for", "function", "if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while"];

/// A JSON value as Luau source.
pub fn luau(v: &Value) -> String {
    match v {
        Value::Null => "nil".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.as_f64().map_or("0".into(), |f| if f == f.trunc() && f.abs() < 1e15 { format!("{f:.0}") } else { format!("{f}") }),
        Value::String(s) => quote(s),
        Value::Array(a) => format!("{{ {} }}", a.iter().map(luau).collect::<Vec<_>>().join(", ")),
        Value::Object(m) => {
            if let (1, Some(Value::Array(p))) = (m.len(), m.get("vec3")) { return format!("vec3({})", p.iter().map(luau).collect::<Vec<_>>().join(", ")); }
            let plain = |k: &str| k.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !WORDS.contains(&k);
            format!("{{ {} }}", m.iter().map(|(k, v)| format!("{} = {}", if plain(k) { k.clone() } else { format!("[{}]", quote(k)) }, luau(v))).collect::<Vec<_>>().join(", "))
        }
    }
}

/// Reads a Luau value back into the same JSON form.
pub fn from_lua(v: &mlua::Value) -> Value {
    match v {
        mlua::Value::Boolean(b) => json!(b),
        mlua::Value::Integer(i) => json!(i),
        mlua::Value::Number(n) => json!(n),
        mlua::Value::String(s) => json!(s.to_string_lossy()),
        mlua::Value::Vector(p) => vec3(bevy::math::vec3(p.x(), p.y(), p.z())),
        mlua::Value::Table(t) => {
            let n = t.raw_len();
            if n > 0 { return Value::Array((1..=n).filter_map(|i| t.raw_get::<mlua::Value>(i).ok()).map(|v| from_lua(&v)).collect()); }
            let mut m = Map::new();
            for (k, v) in t.pairs::<mlua::Value, mlua::Value>().flatten() { if let mlua::Value::String(k) = k { m.insert(k.to_string_lossy(), from_lua(&v)); } }
            Value::Object(m)
        }
        _ => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_edits_read_back_the_same() {
        let mut e = Edits::default();
        e.set("crate#2", "pos", vec3(bevy::math::vec3(1.25, -0.5, 1e-9)));
        e.set("crate#2", "light.intensity", json!(4));
        e.set("a \"b\"\\\n#1", "tags", json!(["x", "end"]));
        e.set("a \"b\"\\\n#1", "data", json!({"end": 1, "ok": true, "two words": "\u{1}é"}));
        e.remove("lamp#1");
        e.add.push(json!({"prefab": "crate", "pos": {"vec3": [1.0, 2.0, 3.0]}}).as_object().unwrap().clone());
        e.set("+1", "rot", vec3(bevy::math::vec3(0.0, 90.0, 0.0)));
        e.env.insert("exposure".into(), json!(0.5));
        let lua = mlua::Lua::new();
        lua.set_compiler(mlua::chunk::Compiler::new().set_vector_ctor("vec3"));
        lua.globals().set("vec3", lua.create_function(|_, (x, y, z): (f32, f32, f32)| Ok(mlua::Vector::new(x, y, z))).unwrap()).unwrap();
        let v: mlua::Value = lua.load(e.to_luau()).eval().unwrap();
        let back = Edits::from_json(&from_lua(&v));
        assert!(back == e, "{}\n{}", e.to_luau(), back.to_luau());
    }

    #[test]
    fn changes_go_to_the_master_but_places_stay() {
        let mut e = Edits::default();
        e.place("crate#2", &vec3(bevy::math::Vec3::ONE));
        e.set("crate#2", "pos", vec3(bevy::math::vec3(1.0, 2.0, 3.0)));
        e.set("crate#2", "scripts.spin.speed", json!(4));
        e.set("crate#2", "material", json!("lava"));
        let mut m = json!({"scripts": {"spin": {"axis": 1}, "other": {}}, "material": "gold"}).as_object().unwrap().clone();
        assert!(e.to_master("crate#2", &mut m));
        assert_eq!(Value::Object(m), json!({"scripts": {"spin": {"axis": 1, "speed": 4}, "other": {}}, "material": "lava"}));
        assert_eq!(e.about("crate#2"), ["pos"]);
    }
}
