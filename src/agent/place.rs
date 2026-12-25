//! Finds things in the wrong place: floating, buried, stuck in each other, drawn twice or flickering.
//! It works on the visible shapes, as much of a scene has no collider.
use crate::script::{self, Owned, world_api::{self, ModelRef}};
use bevy::math::Affine3A;
use bevy::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};
use ugeo::Bvh;

/// Things this close count as touching; nobody sees the gap.
const TOUCH: f32 = 0.04;

struct Part {
    bvh: Arc<Bvh>,
    to: Affine3A,
    inv: Affine3A,
    lo: Vec3,
    hi: Vec3,
    /// Points of its surface, for asking what they touch.
    pts: Vec<Vec3>,
    tris: Vec<[Vec3; 3]>,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Fixed,
    /// Falls or walks, so it settles by itself.
    Falls,
    /// Moved by code, which may well keep it in the air.
    Driven,
}

pub struct Thing {
    pub id: u64,
    pub key: String,
    name: String,
    parts: Vec<Part>,
    pub lo: Vec3,
    pub hi: Vec3,
    kind: Kind,
    /// The scene says it belongs in the air.
    free: bool,
    model: String,
    looks: HashSet<String>,
}

fn apart(al: Vec3, ah: Vec3, bl: Vec3, bh: Vec3, eps: f32) -> bool {
    (al - eps).cmpgt(bh).any() || (bl - eps).cmpgt(ah).any()
}

impl Part {
    fn closest(&self, p: Vec3) -> f32 {
        self.to.transform_point3(self.bvh.closest(self.inv.transform_point3(p)).0).distance(p)
    }
    fn inside(&self, p: Vec3) -> bool {
        self.bvh.inside(self.inv.transform_point3(p))
    }
    /// Distance and the direction the surface faces.
    fn ray(&self, o: Vec3, d: Vec3, max: f32) -> Option<(f32, Vec3)> {
        let l = self.inv.transform_vector3(d);
        let k = l.length();
        let h = self.bvh.raycast(self.inv.transform_point3(o), l / k, max * k)?;
        Some((h.t / k, self.inv.matrix3.transpose().mul_vec3(h.normal).normalize_or_zero()))
    }
    fn touches(&self, o: &Part) -> bool {
        if apart(self.lo, self.hi, o.lo, o.hi, TOUCH) { return false; }
        let (lo, hi) = (self.lo.max(o.lo) - TOUCH, self.hi.min(o.hi) + TOUCH);
        let near = |a: &Part, b: &Part| a.pts.iter().filter(|p| p.cmpge(lo).all() && p.cmple(hi).all()).take(400).any(|p| b.closest(*p) < TOUCH);
        // Long things can cross without a corner anywhere near.
        let cross = |a: &Part, b: &Part| a.tris.iter().filter(|t| !apart(t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]), lo, hi, 0.0)).take(200).any(|t| (0..3).any(|i| { let d = t[(i + 1) % 3] - t[i]; let l = d.length(); l > 1e-4 && b.ray(t[i], d / l, l).is_some() }));
        near(self, o) || near(o, self) || cross(self, o) || cross(o, self)
    }
}

impl Thing {
    fn touches(&self, o: &Thing) -> bool {
        !apart(self.lo, self.hi, o.lo, o.hi, TOUCH) && self.parts.iter().any(|a| o.parts.iter().any(|b| a.touches(b)))
    }
    fn footprint(&self) -> f32 {
        let s = self.hi - self.lo;
        s.x * s.z
    }
    /// Its lowest points, where it would stand.
    fn feet(&self) -> Vec<Vec3> {
        let edge = self.lo.y + (self.hi.y - self.lo.y) * 0.04 + 0.01;
        let mut v: Vec<Vec3> = self.parts.iter().flat_map(|p| &p.pts).filter(|p| p.y <= edge).copied().collect();
        let k = v.len().div_ceil(40).max(1);
        v = v.into_iter().step_by(k).collect();
        v.push(vec3((self.lo.x + self.hi.x) * 0.5, self.lo.y, (self.lo.z + self.hi.z) * 0.5));
        v
    }
    /// Points spread through its volume.
    fn fill(&self) -> Vec<Vec3> {
        const N: i32 = 7;
        let s = (self.hi - self.lo) / N as f32;
        (0..N * N * N).map(|i| self.lo + s * (vec3((i % N) as f32, (i / N % N) as f32, (i / N / N) as f32) + 0.5)).filter(|p| self.parts.iter().any(|q| q.inside(*p))).collect()
    }
}

pub fn gather(w: &mut World) -> Vec<Thing> {
    // The scene's own names for things, and what it says about them.
    let said = script::exec(w, "world._placed()", Duration::from_secs(5)).unwrap_or_default();
    let said: HashMap<u64, (String, bool, bool)> = said.trim_matches('"').split(";;").filter_map(|l| { let mut f = l.split("||"); Some((f.next()?.parse().ok()?, (f.next()?.to_string(), f.next()? == "1", f.next()? == "1"))) }).collect();
    let tops: Vec<(Entity, String)> = w.query_filtered::<(Entity, &Name), (With<Owned>, Without<ChildOf>)>().iter(w).map(|(e, n)| (e, n.to_string())).filter(|(_, n)| !n.starts_with("scatter ") && !n.starts_with("__") && n != "shard" && n != "trail" && n != "decal").collect();
    let mut cache: HashMap<usize, Arc<Bvh>> = HashMap::new();
    let mut out = Vec::new();
    for (e, name) in tops {
        let (mut parts, mut looks, mut model) = (Vec::new(), HashSet::new(), String::new());
        let mut stack = vec![e];
        while let Some(x) = stack.pop() {
            if w.get::<Visibility>(x).is_some_and(|v| *v == Visibility::Hidden) { continue; }
            if let Some(c) = w.get::<Children>(x) { stack.extend(c.iter()); }
            if let Some(s) = w.get::<world_api::Shown>(x) { looks.insert(s.0.clone()); }
            let Some(m) = w.get::<ModelRef>(x) else { continue };
            if m.model.geo.is_empty() { continue; }
            if x == e { model = m.id.clone(); }
            let geo = m.model.geo.clone();
            let to = world_api::world_tf(w, x);
            if to.matrix3.determinant().abs() < 1e-9 { continue; }
            let bvh = cache.entry(Arc::as_ptr(&geo) as usize).or_insert_with(|| Arc::new(Bvh::new(&geo))).clone();
            let k = geo.pos.len().div_ceil(3000).max(1);
            let mut pts: Vec<Vec3> = geo.pos.iter().step_by(k).map(|p| to.transform_point3(*p)).collect();
            // Skipping points must not lose the corners it stands on.
            for d in [Vec3::X, Vec3::Y, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Y, Vec3::NEG_Z] { if let Some(p) = geo.pos.iter().map(|p| to.transform_point3(*p)).max_by(|a, b| a.dot(d).total_cmp(&b.dot(d))) { pts.push(p); } }
            let (lo, hi) = pts.iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), p| (a.min(*p), b.max(*p)));
            let n = geo.tri_count();
            let tris = (0..n).step_by(n.div_ceil(1500).max(1)).map(|t| geo.tri(t).map(|p| to.transform_point3(p))).collect();
            parts.push(Part { bvh, to, inv: to.inverse(), lo, hi, pts, tris });
        }
        if parts.is_empty() || name == "__grid" { continue; }
        let (lo, hi) = parts.iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), p| (a.min(p.lo), b.max(p.hi)));
        // The sky, a sea or far scenery is not placed on anything.
        if (hi - lo).max_element() > 3000.0 { continue; }
        use avian3d::prelude::RigidBody;
        if w.get::<avian3d::prelude::Sensor>(e).is_some() { continue; }
        let (key, free, scripted) = said.get(&e.to_bits()).cloned().unwrap_or((name.clone(), false, false));
        let kind = match w.get::<RigidBody>(e) { Some(RigidBody::Dynamic) => Kind::Falls, _ if w.get::<world_api::Walker>(e).is_some() => Kind::Falls, Some(RigidBody::Kinematic) => Kind::Driven, _ if scripted => Kind::Driven, _ => Kind::Fixed };
        out.push(Thing { id: e.to_bits(), key, name, parts, lo, hi, kind, free, model, looks });
    }
    out
}

pub fn ground(w: &mut World, p: Vec3) -> Option<f32> {
    let mut t = w.remove_resource::<crate::terrain::Terrain>()?;
    let h = t.height(w, p.x, p.z).ok();
    w.insert_resource(t);
    h
}

/// Whether something else stands between two points.
pub fn hides(things: &[Thing], own: usize, eye: Vec3, p: Vec3, max: f32) -> bool {
    if max <= 0.0 { return false; }
    let d = (p - eye).normalize_or_zero();
    let end = eye + d * max;
    things.iter().enumerate().any(|(i, t)| i != own && !apart(t.lo, t.hi, eye.min(end), eye.max(end), 0.0) && t.parts.iter().any(|q| q.ray(eye, d, max).is_some_and(|h| h.0 > 0.3)))
}

fn at(p: Vec3) -> String {
    format!("({:.1}, {:.1}, {:.1})", p.x, p.y, p.z)
}

/// What looks wrong, worst first. Repeats of the same thing are told once.
pub fn report(w: &mut World, limit: usize) -> Vec<String> {
    let start = Instant::now();
    let late = || start.elapsed() > Duration::from_secs(6);
    let things = gather(w);
    let n = things.len();
    if n == 0 { return vec![]; }
    let land = w.contains_resource::<crate::terrain::Terrain>();
    let now = w.resource::<Time<Virtual>>().elapsed_secs_wrapped();

    // Pairs whose boxes meet, found by sweeping along x.
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| things[*a].lo.x.total_cmp(&things[*b].lo.x));
    let mut pairs = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    for i in order {
        open.retain(|j| things[*j].hi.x + TOUCH * 2.0 >= things[i].lo.x);
        for j in &open { if !apart(things[i].lo, things[i].hi, things[*j].lo, things[*j].hi, TOUCH) { pairs.push((*j, i)); } }
        open.push(i);
    }

    // Everything that touches belongs together; what no such group connects to the ground floats.
    let mut group: Vec<usize> = (0..n).collect();
    fn root(g: &mut [usize], mut i: usize) -> usize { while g[i] != i { g[i] = g[g[i]]; i = g[i]; } i }
    let mut close = Vec::new();
    for (a, b) in pairs {
        if late() { break; }
        if things[a].touches(&things[b]) {
            let (x, y) = (root(&mut group, a), root(&mut group, b));
            group[x] = y;
            close.push((a, b));
        }
    }
    let group: Vec<usize> = (0..n).map(|i| root(&mut group, i)).collect();
    let mut sets: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, g) in group.iter().enumerate() { sets.entry(*g).or_default().push(i); }
    let widest = |s: &[usize]| s.iter().map(|i| things[*i].footprint()).fold(0.0, f32::max);
    let most = sets.values().map(|s| widest(s)).fold(0.0, f32::max);

    // (severity, what it is, name, words about one of them, where)
    let mut notes: Vec<(f32, &str, String, String, f32)> = Vec::new();
    for s in sets.values() {
        if late() { break; }
        if !land && widest(s) >= most * 0.3 { continue; }
        let mut held = false;
        for i in s {
            let t = &things[*i];
            if t.free { held = true; break; }
            for p in t.feet() {
                if late() { held = true; break; }
                if land && ground(w, p).is_some_and(|h| h + TOUCH * 2.0 >= p.y) || w.resource::<crate::sim::Sea>().depth(p, now).is_some_and(|d| d > -0.5) { held = true; break; }
            }
            if held { break; }
        }
        if held { continue; }
        let low = *s.iter().min_by(|a, b| things[**a].lo.y.total_cmp(&things[**b].lo.y)).unwrap();
        // One that code moves carries the others along.
        if s.iter().any(|i| things[*i].kind == Kind::Driven) { continue; }
        let t = &things[low];
        let mut gap: Option<(f32, String)> = None;
        for p in t.feet() {
            for (j, o) in things.iter().enumerate().filter(|(j, _)| group[*j] != group[low]) {
                if p.x < o.lo.x || p.x > o.hi.x || p.z < o.lo.z || p.z > o.hi.z || o.lo.y > p.y { continue; }
                for q in &o.parts { if let Some((d, _)) = q.ray(p, Vec3::NEG_Y, 1e4) && gap.as_ref().is_none_or(|g| d < g.0) { gap = Some((d, things[j].key.clone())); } }
            }
            if land && let Some(h) = ground(w, p) && gap.as_ref().is_none_or(|g| p.y - h < g.0) { gap = Some((p.y - h, "the ground".into())); }
        }
        // Perhaps it was meant for a wall or a ceiling.
        let mut side: Option<(f32, String)> = None;
        for o in things.iter().enumerate().filter(|(j, o)| group[*j] != group[low] && !apart(t.lo, t.hi, o.lo, o.hi, 0.6)).map(|x| x.1) {
            for (a, b) in t.parts.iter().flat_map(|a| o.parts.iter().map(move |b| (a, b))) {
                let k = a.pts.len().div_ceil(150).max(1);
                let d = a.pts.iter().step_by(k).map(|p| b.closest(*p)).fold(f32::MAX, f32::min).min(b.pts.iter().filter(|p| !apart(**p, **p, a.lo, a.hi, 0.6)).take(150).map(|p| a.closest(*p)).fold(f32::MAX, f32::min));
                if side.as_ref().is_none_or(|s| d < s.0) { side = Some((d, o.key.clone())); }
            }
        }
        let far = gap.as_ref().map_or(f32::MAX, |g| g.0);
        if t.kind == Kind::Falls {
            if far > 0.4 { notes.push((2.0, "falls when the game starts", t.name.clone(), match &gap { Some((d, o)) => format!("{} falls {d:.2} m onto {o}", t.key), None => format!("{} falls forever, there is nothing under it", t.key) }, t.lo.y)); }
            continue;
        }
        let mut say = match &gap { Some((d, o)) => format!("{} at {} floats {d:.2} m above {o}", t.key, at((t.lo + t.hi) * 0.5)), None => format!("{} at {} floats with nothing under it", t.key, at((t.lo + t.hi) * 0.5)) };
        if let Some((d, o)) = side && d < far * 0.8 { say += &format!(", {d:.2} m away from {o}"); }
        if s.len() > 1 { let mut l: Vec<&str> = s.iter().filter(|i| **i != low).map(|i| things[*i].key.as_str()).collect(); l.sort(); let more = l.len().saturating_sub(4); l.truncate(4); say += &format!(", and with it {}{}", l.join(", "), if more > 0 { format!(" and {more} more") } else { String::new() }); }
        notes.push((3.0 + far.min(5.0) * 0.1, "float", t.name.clone(), say, 0.0));
    }

    for t in &things {
        if land && !late() && t.kind == Kind::Fixed && !t.free {
            let v: Vec<Vec3> = { let f = t.fill(); if f.len() > 5 { f } else { t.parts.iter().flat_map(|p| p.pts.iter().step_by(p.pts.len().div_ceil(30).max(1))).copied().collect() } };
            let under = v.iter().step_by(v.len().div_ceil(60).max(1)).filter(|p| ground(w, **p).is_some_and(|h| h > p.y)).count() as f32 / v.len().div_ceil(v.len().div_ceil(60).max(1)) as f32;
            if under > 0.65 { notes.push((2.5, "underground", t.name.clone(), format!("{} at {} is {:.0}% underground", t.key, at((t.lo + t.hi) * 0.5), under * 100.0), 0.0)); }
        }
    }

    for (a, b) in close {
        if late() { break; }
        let (s, l) = if things[a].footprint() * (things[a].hi.y - things[a].lo.y) <= things[b].footprint() * (things[b].hi.y - things[b].lo.y) { (&things[a], &things[b]) } else { (&things[b], &things[a]) };
        if (s.model == l.model || s.name == l.name) && s.lo.distance(l.lo) < 0.01 && s.hi.distance(l.hi) < 0.01 {
            notes.push((3.5, "twice in one place", s.name.clone(), format!("{} and {} stand in the same place, at {}", s.key, l.key, at((s.lo + s.hi) * 0.5)), 0.0));
            continue;
        }
        // What moves by itself does not stay where it was put.
        if s.kind == Kind::Driven || l.kind == Kind::Driven { continue; }
        let v = s.fill();
        if v.len() >= 6 {
            let hit: Vec<&Vec3> = v.iter().filter(|p| l.parts.iter().any(|q| q.inside(**p))).collect();
            let share = hit.len() as f32 / v.len() as f32;
            let deep = hit.iter().step_by(hit.len().div_ceil(40).max(1)).map(|p| l.parts.iter().filter(|q| q.inside(**p)).map(|q| q.closest(**p)).fold(0.0, f32::max)).fold(0.0, f32::max);
            let falls = s.kind == Kind::Falls || l.kind == Kind::Falls;
            if falls && deep > 0.04 && share > 0.02 { notes.push((4.0, "stuck", s.name.clone(), format!("{} is stuck {:.2} m deep in {}, physics will throw them apart", s.key, deep, l.key), 0.0)); continue; }
            if !falls && share > 0.6 { notes.push((2.0 + share, "inside", s.name.clone(), format!("{} at {} is {:.0}% inside {}", s.key, at((s.lo + s.hi) * 0.5), share * 100.0, l.key), 0.0)); continue; }
        }
        // Two faces in exactly the same plane fight for every pixel.
        if s.looks == l.looks && s.looks.len() == 1 { continue; }
        let (lo, hi) = (s.lo.max(l.lo), s.hi.min(l.hi));
        let mut area = 0.0;
        for d in [Vec3::NEG_Y, Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            let (u, v) = if d.x != 0.0 { (Vec3::Y, Vec3::Z) } else if d.y != 0.0 { (Vec3::X, Vec3::Z) } else { (Vec3::X, Vec3::Y) };
            let size = (hi - lo).max(Vec3::ZERO);
            let (su, sv) = (size.dot(u), size.dot(v));
            if su * sv < 0.004 { continue; }
            let from = if d.dot(Vec3::ONE) < 0.0 { hi } else { lo };
            let base = (lo * (u + v)) + from * d.abs() - d * 0.02;
            let depth = size.dot(d.abs()) + 0.04;
            let mut same = 0;
            for i in 0..36 {
                let o = base + u * su * ((i % 6) as f32 + 0.5) / 6.0 + v * sv * ((i / 6) as f32 + 0.5) / 6.0;
                let hit = |t: &Thing| t.parts.iter().filter_map(|q| q.ray(o, d, depth)).min_by(|a, b| a.0.total_cmp(&b.0));
                if let (Some(x), Some(y)) = (hit(s), hit(l)) && (x.0 - y.0).abs() < 0.0008 && x.1.dot(d) < -0.9 && x.1.dot(y.1) > 0.999 { same += 1; }
            }
            area += same as f32 / 36.0 * su * sv;
        }
        if area > 0.02 { notes.push((1.0 + area.min(1.0), "flicker", s.name.clone(), format!("{} and {} share a surface of {area:.2} m² at {}, which flickers; move one by a centimetre", s.key, l.key, at((lo + hi) * 0.5)), 0.0)); }
    }

    // The same mistake made twenty times is one line.
    let mut by: BTreeMap<(&str, String), Vec<(f32, String)>> = BTreeMap::new();
    for (k, what, name, say, _) in notes { by.entry((what, name)).or_default().push((k, say)); }
    let mut l: Vec<(f32, String)> = by.into_iter().map(|(_, mut v)| {
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        let more = v.len() - 1;
        let k = v[0].0;
        (k, format!("{}{}", v.swap_remove(0).1, if more > 0 { format!(" (and {more} more like it)") } else { String::new() }))
    }).collect();
    l.sort_by(|a, b| b.0.total_cmp(&a.0));
    let all = l.len();
    let mut l: Vec<String> = l.into_iter().take(limit).map(|x| x.1).collect();
    if all > limit { l.push(format!("... {} more kinds; `inspect` with placement: true lists all", all - limit)); }
    if late() { l.push("(the scene is large: only part of it was checked)".into()); }
    l
}
