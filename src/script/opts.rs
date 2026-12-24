//! Conversions between Luau values and engine types, with errors that say how to fix the call.
use bevy::math::*;
use mlua::prelude::*;
use std::cell::RefCell;

pub fn err<T>(m: impl std::fmt::Display) -> LuaResult<T> {
    Err(LuaError::runtime(m.to_string()))
}

pub fn describe(v: &LuaValue) -> String {
    match v {
        LuaValue::String(s) => format!("string \"{}\"", s.to_string_lossy()),
        LuaValue::Number(n) => format!("number {n}"),
        LuaValue::Integer(n) => format!("number {n}"),
        LuaValue::Boolean(b) => format!("{b}"),
        LuaValue::UserData(u) => u.type_name().ok().map(|s| s.to_string_lossy()).unwrap_or_else(|| "object".into()),
        v => v.type_name().to_string(),
    }
}

fn numbers(t: &LuaTable, names: &[&str], max: usize) -> LuaResult<Vec<f32>> {
    let mut v = Vec::with_capacity(max);
    if t.raw_len() > 0 {
        for x in t.sequence_values::<f32>() {
            v.push(x?);
        }
    } else {
        for n in names.iter().take(max) {
            match t.get::<Option<f32>>(*n)? {
                Some(x) => v.push(x),
                None => break,
            }
        }
    }
    Ok(v)
}

/// `vec3(x, y, z)`, `{x, y, z}` or a single number for all three axes.
#[derive(Clone, Copy, Debug)]
pub struct V3(pub Vec3);
/// One broken number spreads through physics and rendering, so it is stopped where it enters.
fn finite(v: Vec3) -> LuaResult<V3> {
    if v.is_finite() { Ok(V3(v)) } else { err(format!("this vector is not a real position or direction: vec3({}, {}, {}). It usually comes from dividing by zero", v.x, v.y, v.z)) }
}

impl FromLua for V3 {
    fn from_lua(v: LuaValue, _: &Lua) -> LuaResult<Self> {
        match &v {
            LuaValue::Vector(p) => return finite(vec3(p.x(), p.y(), p.z())),
            LuaValue::Number(n) => return finite(Vec3::splat(*n as f32)),
            LuaValue::Integer(n) => return Ok(V3(Vec3::splat(*n as f32))),
            LuaValue::Table(t) => {
                if let [x, y, z] = numbers(t, &["x", "y", "z"], 3)?[..] {
                    return finite(vec3(x, y, z));
                }
            }
            _ => {}
        }
        err(format!("expected a vector such as vec3(1, 2, 3), got {}", describe(&v)))
    }
}
impl IntoLua for V3 {
    fn into_lua(self, _: &Lua) -> LuaResult<LuaValue> {
        Ok(LuaValue::Vector(mlua::Vector::new(self.0.x, self.0.y, self.0.z)))
    }
}

/// `vec2(x, y)`, `{x, y}` or one number for both.
#[derive(Clone, Copy, Debug)]
pub struct V2(pub Vec2);
impl FromLua for V2 {
    fn from_lua(v: LuaValue, _: &Lua) -> LuaResult<Self> {
        match &v {
            LuaValue::Vector(p) => return Ok(V2(vec2(p.x(), p.y()))),
            LuaValue::Number(n) => return Ok(V2(Vec2::splat(*n as f32))),
            LuaValue::Integer(n) => return Ok(V2(Vec2::splat(*n as f32))),
            LuaValue::Table(t) => {
                if let [x, y, ..] = numbers(t, &["x", "y"], 2)?[..] {
                    return Ok(V2(vec2(x, y)));
                }
            }
            _ => {}
        }
        err(format!("expected a 2D point such as {{1, 2}}, got {}", describe(&v)))
    }
}

/// `"#ff8800"`, a CSS colour name, a linear `vec3(r, g, b)`, or `{r, g, b, a}`.
#[derive(Clone, Copy, Debug)]
pub struct Col(pub Vec4);
impl FromLua for Col {
    fn from_lua(v: LuaValue, lua: &Lua) -> LuaResult<Self> {
        match &v {
            LuaValue::String(s) => {
                let s = s.to_string_lossy();
                if let Ok(c) = bevy::color::Srgba::hex(s.trim_start_matches('#')) {
                    return Ok(Col(lin(c)));
                }
                return match named(&s) {
                    Some(h) => Ok(Col(lin(bevy::color::Srgba::hex(h).unwrap()))),
                    None => err(format!("\"{s}\" is not a colour: use a hex code like \"#ff8800\" or a basic name like \"orange\"")),
                };
            }
            LuaValue::Table(t) => {
                if let [r, g, b, a] = numbers(t, &["r", "g", "b", "a"], 4)?[..] {
                    return Ok(Col(vec4(r, g, b, a)));
                }
            }
            _ => {}
        }
        match V3::from_lua(v.clone(), lua) {
            Ok(c) => Ok(Col(c.0.extend(1.0))),
            Err(_) => err(format!("expected a colour such as \"#ff8800\" or vec3(1, 0.5, 0), got {}", describe(&v))),
        }
    }
}

fn lin(c: bevy::color::Srgba) -> Vec4 {
    let l = bevy::color::LinearRgba::from(c);
    vec4(l.red, l.green, l.blue, l.alpha)
}

fn named(s: &str) -> Option<&'static str> {
    Some(match s {
        "white" => "ffffff", "black" => "000000", "red" => "e5342c", "green" => "3fae49", "blue" => "2f6fe4", "yellow" => "f5d033", "orange" => "f28c28", "purple" => "8a4fd3", "pink" => "ef7fb0", "cyan" => "35c9d6",
        "brown" => "7a5230", "gray" | "grey" => "808080", "gold" => "d9a441", "silver" => "c0c4c8", "teal" => "1f8f8a", "lime" => "9bd62f", "navy" => "1d2f5f", "crimson" => "b3173a",
        _ => return None,
    })
}

/// Euler degrees `(pitch, yaw, roll)` applied yaw first, or a quaternion.
#[derive(Clone, Copy, Debug)]
pub struct Rot(pub Quat);
impl FromLua for Rot {
    fn from_lua(v: LuaValue, lua: &Lua) -> LuaResult<Self> {
        if let LuaValue::UserData(u) = &v
            && let Ok(q) = u.borrow::<Q>()
        {
            return Ok(Rot(q.0));
        }
        match V3::from_lua(v.clone(), lua) {
            Ok(e) => Ok(Rot(euler(e.0))),
            Err(e) if e.to_string().contains("dividing by zero") => Err(e),
            Err(_) => err(format!("expected a rotation in degrees such as vec3(0, 90, 0), or a quat, got {}", describe(&v))),
        }
    }
}

pub fn euler(d: Vec3) -> Quat {
    Quat::from_euler(EulerRot::YXZ, d.y.to_radians(), d.x.to_radians(), d.z.to_radians())
}
pub fn to_euler(q: Quat) -> Vec3 {
    let (y, x, z) = q.to_euler(EulerRot::YXZ);
    vec3(x.to_degrees(), y.to_degrees(), z.to_degrees())
}

/// Quaternion value exposed to scripts.
#[derive(Clone, Copy, Debug)]
pub struct Q(pub Quat);
impl LuaUserData for Q {
    fn add_fields<F: LuaUserDataFields<Self>>(f: &mut F) {
        f.add_field_method_get("euler", |_, q| Ok(V3(to_euler(q.0))));
        f.add_field_method_get("forward", |_, q| Ok(V3(q.0 * Vec3::NEG_Z)));
        f.add_field_method_get("right", |_, q| Ok(V3(q.0 * Vec3::X)));
        f.add_field_method_get("up", |_, q| Ok(V3(q.0 * Vec3::Y)));
    }
    fn add_methods<M: LuaUserDataMethods<Self>>(m: &mut M) {
        m.add_meta_method("__mul", |lua, a, b: LuaValue| match &b {
            LuaValue::UserData(u) => Q((a.0 * u.borrow::<Q>()?.0).normalize()).into_lua(lua),
            _ => V3(a.0 * V3::from_lua(b, lua)?.0).into_lua(lua),
        });
        m.add_method("inverse", |_, a, ()| Ok(Q(a.0.inverse())));
        m.add_method("slerp", |_, a, (b, t): (Rot, f32)| Ok(Q(a.0.slerp(b.0, t))));
        m.add_method("angleTo", |_, a, b: Rot| Ok(a.0.angle_between(b.0).to_degrees()));
        m.add_meta_method("__tostring", |_, a, ()| Ok(format!("quat{:?}", to_euler(a.0))));
    }
}

/// An options table that reports unknown keys, so typos never pass silently.
pub struct Opts {
    t: Option<LuaTable>,
    used: RefCell<Vec<String>>,
    what: String,
}

impl Opts {
    pub fn new(t: Option<LuaTable>, what: impl Into<String>) -> Self {
        Opts { t, used: RefCell::default(), what: what.into() }
    }
    pub fn get<T: FromLua>(&self, k: &str) -> LuaResult<Option<T>> {
        self.used.borrow_mut().push(k.into());
        let Some(t) = &self.t else { return Ok(None) };
        match t.get::<LuaValue>(k)? {
            LuaValue::Nil => Ok(None),
            v => T::from_lua(v, &t.weak_lua().upgrade()).map(Some).map_err(|e| LuaError::runtime(format!("{}: `{k}`: {}", self.what, plain(&e)))),
        }
    }
    pub fn or<T: FromLua>(&self, k: &str, d: T) -> LuaResult<T> {
        Ok(self.get(k)?.unwrap_or(d))
    }
    pub fn f(&self, k: &str, d: f32) -> LuaResult<f32> {
        self.or(k, d)
    }
    pub fn u(&self, k: &str, d: u32) -> LuaResult<u32> {
        Ok(self.get::<f32>(k)?.map_or(d, |x| x.max(0.0).round() as u32))
    }
    pub fn v3(&self, k: &str, d: Vec3) -> LuaResult<Vec3> {
        Ok(self.get::<V3>(k)?.map_or(d, |v| v.0))
    }
    pub fn col(&self, k: &str, d: Vec3) -> LuaResult<Vec3> {
        Ok(self.get::<Col>(k)?.map_or(d, |v| v.0.truncate()))
    }
    pub fn flag(&self, k: &str, d: bool) -> LuaResult<bool> {
        self.or(k, d)
    }
    pub fn s(&self, k: &str) -> LuaResult<Option<String>> {
        self.get(k)
    }
    pub fn text(&self, k: &str) -> LuaResult<String> {
        Ok(self.get::<String>(k)?.unwrap_or_default())
    }
    /// Marks keys as handled elsewhere.
    pub fn allow(&self, keys: &[&str]) {
        self.used.borrow_mut().extend(keys.iter().map(|k| k.to_string()));
    }
    pub fn table(&self) -> Option<&LuaTable> {
        self.t.as_ref()
    }
    /// Call after reading everything.
    pub fn finish(&self) -> LuaResult<()> {
        let Some(t) = &self.t else { return Ok(()) };
        let used = self.used.borrow();
        for p in t.pairs::<LuaValue, LuaValue>() {
            let (k, _) = p?;
            let LuaValue::String(k) = &k else { continue };
            let k = k.to_string_lossy();
            if !used.contains(&k) {
                return err(unknown(&self.what, &k, used.iter().map(|s| s.as_str())));
            }
        }
        Ok(())
    }
}

/// "unknown option" text with the closest match and the full list.
pub fn unknown<'a>(what: &str, k: &str, valid: impl Iterator<Item = &'a str>) -> String {
    let mut v: Vec<&str> = valid.collect();
    v.sort_unstable();
    v.dedup();
    let near = v.iter().map(|c| (distance(&k.to_lowercase(), &c.to_lowercase()), *c)).min().filter(|(d, _)| *d <= 2.max(k.len() / 3));
    let hint = near.map(|(_, c)| format!(" Did you mean `{c}`?")).unwrap_or_default();
    format!("{what}: unknown `{k}`.{hint} Valid: {}", v.join(", "))
}

pub fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for j in 0..b.len() {
            let c = (prev + (ca != b[j]) as usize).min(row[j] + 1).min(row[j + 1] + 1);
            prev = std::mem::replace(&mut row[j + 1], c);
        }
    }
    row[b.len()]
}

/// The useful part of a Luau error: where it happened, what went wrong, and who called it.
pub fn plain(e: &LuaError) -> String {
    let (mut msg, mut trace) = (String::new(), Vec::<String>::new());
    let places = |t: &str| -> Vec<String> {
        t.lines().map(str::trim).filter(|l| (l.contains(".luau:") || l.starts_with("exec:")) && !l.contains("prelude.luau")).map(|l| l.replace(": in function <anonymous>", "").replace(": in ?", "")).collect()
    };
    fn walk(e: &LuaError, msg: &mut String, trace: &mut Vec<String>, places: &dyn Fn(&str) -> Vec<String>) {
        match e {
            LuaError::CallbackError { traceback, cause } => {
                // Inner frames are closer to the mistake, so they go first.
                let mut p = places(traceback);
                p.append(trace);
                *trace = p;
                walk(cause, msg, trace, places);
            }
            LuaError::WithContext { context, cause } => {
                *msg += &format!("{context}: ");
                walk(cause, msg, trace, places);
            }
            LuaError::RuntimeError(m) => {
                let mut it = m.split("\nstack traceback:");
                *msg += it.next().unwrap_or(m).trim_end();
                if let Some(t) = it.next() {
                    let mut p = places(t);
                    p.append(trace);
                    *trace = p;
                }
            }
            LuaError::SyntaxError { message, .. } => *msg += message,
            e => *msg += &e.to_string(),
        }
    }
    walk(e, &mut msg, &mut trace, &places);
    let spot = |l: &str| -> String { l.split(' ').next().unwrap_or("").trim_end_matches(':').to_string() };
    let mut seen: Vec<String> = Vec::new();
    // A message raised by the engine has no position of its own.
    let starts_with_place = msg.split_whitespace().next().is_some_and(|w| (w.contains(".luau:") || w.starts_with("exec:")) && w.ends_with(':'));
    if starts_with_place {
        seen.push(spot(&msg));
    } else if let Some(l) = trace.first() {
        msg = format!("{}: {msg}", spot(l));
        seen.push(spot(l));
    }
    if let Some(m) = super::hints::explain(&msg) { msg = m; }
    for l in trace {
        let s = spot(&l);
        if !msg.contains(&s) && !seen.contains(&s) && seen.len() < 5 {
            msg += &format!("\n  called from {s}");
            seen.push(s);
        }
    }
    msg
}

/// Named numbers, vectors and colours for shader code: `(name, value, component count)`.
pub fn uniforms(t: Option<LuaTable>, what: &str, max: usize) -> LuaResult<Vec<(String, Vec4, u8)>> {
    let Some(t) = t else { return Ok(vec![]) };
    let mut out = Vec::new();
    for p in t.pairs::<String, LuaValue>() {
        let (k, v) = p?;
        ident(&k, what)?;
        let (v, n) = uniform(&v, &t.weak_lua().upgrade()).map_err(|_| LuaError::runtime(format!("{what}: uniform `{k}` must be a number, bool, vector or colour, got {}", describe(&v))))?;
        out.push((k, v, n));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    if out.len() > max {
        return err(format!("{what}: {} uniforms, but the limit is {max}. Pack related numbers into vectors", out.len()));
    }
    Ok(out)
}

pub fn uniform(v: &LuaValue, lua: &Lua) -> LuaResult<(Vec4, u8)> {
    Ok(match v {
        LuaValue::Number(n) => (Vec4::splat(*n as f32), 1),
        LuaValue::Integer(n) => (Vec4::splat(*n as f32), 1),
        LuaValue::Boolean(b) => (Vec4::splat(*b as u8 as f32), 1),
        LuaValue::String(_) => (Col::from_lua(v.clone(), lua)?.0, 3),
        LuaValue::Table(t) => match numbers(t, &["x", "y", "z", "w"], 4)?[..] {
            [a, b] => (vec4(a, b, 0.0, 0.0), 2),
            [a, b, c] => (vec4(a, b, c, 0.0), 3),
            [a, b, c, d] => (vec4(a, b, c, d), 4),
            _ => return err("bad length"),
        },
        v => (V3::from_lua(v.clone(), lua)?.0.extend(0.0), 3),
    })
}

/// Shader names must be plain identifiers that do not collide with the template's own.
pub fn ident(k: &str, what: &str) -> LuaResult<()> {
    const TAKEN: &[&str] = &["s", "c", "p", "n", "t", "U", "G", "K", "uv", "px", "time", "color", "pbr", "let", "var", "fn", "if", "for", "loop", "return", "true", "false", "struct", "const"];
    let ok = k.chars().enumerate().all(|(i, c)| c == '_' || c.is_ascii_alphabetic() || (i > 0 && c.is_ascii_digit())) && !k.is_empty() && !k.starts_with("__");
    if !ok || TAKEN.contains(&k) {
        return err(format!("{what}: `{k}` cannot be used as a shader name; pick a longer plain identifier"));
    }
    Ok(())
}
