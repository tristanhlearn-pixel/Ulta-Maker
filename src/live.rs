//! Bounced light in real time, with nothing to bake. Spare processor cores follow light rays through a
//! simplified copy of the scene, from two grids of points that travel with the camera: a fine one around
//! it and a coarse one beyond. Whatever changes (the sun, a lamp, a wall that falls) shows within a few
//! passes, and when nothing changes the grids settle and the work stops. No special graphics hardware
//! is needed.
use crate::env::{self, EnvState, MainCamera, SkyKind};
use crate::gi::{self, Lamp, Surface};
use crate::script::{Owned, assets::Model, world_api::ModelRef};
use bevy::light::{IrradianceVolume, LightProbe};
use bevy::math::{Affine3A, Mat3A, Vec3A};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use rayon::prelude::*;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};
use ugeo::{Bvh, Geo, noise::Rng};

const NX: usize = 32;
const NY: usize = 16;
const NZ: usize = 32;
const COUNT: usize = NX * NY * NZ;
/// Layers of the picture: six sides in pairs for both grids, the way to the walls, and one for notes.
const LAYERS: usize = NZ * 8 + 1;
/// The coarse grid's cells are this many times larger.
const STEP: f32 = 4.0;
/// Passes after the last change until everything has settled.
const CALM: u32 = 40;
const RAYS: usize = 24;
/// Width of the mirror image's faces.
const SIDE: usize = 128;
const AXES: [Vec3; 6] = [Vec3::NEG_X, Vec3::X, Vec3::NEG_Y, Vec3::Y, Vec3::NEG_Z, Vec3::Z];

/// How an entity's materials look to light: one surface for each, and which of them stop light.
#[derive(Component, Clone)]
pub struct Lit {
    model: usize,
    surf: Arc<Vec<Surface>>,
    solid: u64,
}

/// A model reduced to what light can tell.
struct Shape {
    bvh: Bvh,
    /// Material and tint of each triangle.
    tri: Vec<(u16, Vec3)>,
    /// Keeps the address that names it from being used again.
    _model: Option<Arc<Model>>,
}

struct Thing {
    id: u64,
    model: Option<Arc<Model>>,
    /// Shapes made for the occasion, such as the ground.
    made: Option<Arc<Geo>>,
    tf: Affine3A,
    surf: Arc<Vec<Surface>>,
    solid: u64,
    lo: Vec3,
    hi: Vec3,
}

struct Snapshot {
    things: Vec<Thing>,
    lamps: Vec<Lamp>,
    sun: Vec3,
    sun_dir: Vec3,
    sky: Arc<(Vec<Vec3>, usize)>,
    ambient: f32,
    eye: Vec3,
    cell: f32,
    version: u64,
    /// A new scene: forget everything.
    fresh: bool,
}

struct Shared {
    out: Mutex<Option<Out>>,
    version: AtomicU64,
    /// Passes done since `version` arrived.
    passes: AtomicU32,
}

struct Out {
    data: Vec<u8>,
    center: Vec3,
    size: Vec3,
    /// Where the fine grid is; reflections are taken from the mirror image within it.
    near: (Vec3, Vec3),
    /// Newly filtered: soft and sharp versions of the surroundings.
    mirror: Option<(Image, Image)>,
}

/// What one would see in every direction from near the camera.
struct Mirror {
    at: Vec3,
    sum: Vec<Vec3>,
    n: u32,
    /// Averages over the six sides of the picture last given out.
    cube: Option<[Vec3; 6]>,
    /// Looks since the light or the scene changed.
    since: u32,
}

/// The worker, as the game sees it.
#[derive(Resource)]
pub struct Live {
    tx: mpsc::Sender<Snapshot>,
    shared: Arc<Shared>,
    probe: Entity,
    mirror: Entity,
    key: u64,
    version: u64,
    last: Instant,
    sky: Option<(u64, Arc<(Vec<Vec3>, usize)>)>,
    ground: Option<(u64, Arc<Geo>, Arc<Vec<Surface>>)>,
    /// Where things were when they last counted as moved.
    placed: HashMap<u64, Affine3A>,
    fresh: bool,
}

// ---------------------------------------------------------------- the scene as rays see it

struct Placed {
    inv: Affine3A,
    /// Turns the model's normals into the world's.
    turn: Mat3A,
    shape: Arc<Shape>,
    surf: Arc<Vec<Surface>>,
    /// Its glow is found by aiming at it, so rays that happen to hit it must not count it again.
    aimed: bool,
}

/// Something that glows.
struct Glow {
    center: Vec3,
    radius: f32,
    /// Corners, light given off, and the area of this and all triangles before.
    tris: Vec<([Vec3; 3], Vec3, f32)>,
    power: f32,
}

struct Node {
    lo: Vec3,
    hi: Vec3,
    /// First child, or the first thing when `count` is not 0.
    first: u32,
    count: u32,
}

struct World_ {
    nodes: Vec<Node>,
    items: Vec<Placed>,
    glows: Vec<Glow>,
    lamps: Vec<Lamp>,
    sun: Vec3,
    sun_dir: Vec3,
    sky: Arc<(Vec<Vec3>, usize)>,
    ambient: f32,
}

struct Hit {
    t: f32,
    normal: Vec3,
    /// Colour reflected and light given off; `None` when seen from behind.
    surf: Option<(Vec3, Vec3)>,
    aimed: bool,
}

fn tree(boxes: &[(Vec3, Vec3)]) -> (Vec<Node>, Vec<u32>) {
    let mut order: Vec<u32> = (0..boxes.len() as u32).collect();
    let mut nodes = vec![Node { lo: Vec3::ZERO, hi: Vec3::ZERO, first: 0, count: 0 }];
    if boxes.is_empty() { return (nodes, order); }
    let mut stack = vec![(0usize, 0usize, boxes.len())];
    while let Some((n, a, b)) = stack.pop() {
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for i in &order[a..b] { lo = lo.min(boxes[*i as usize].0); hi = hi.max(boxes[*i as usize].1); }
        nodes[n] = Node { lo, hi, first: a as u32, count: (b - a) as u32 };
        if b - a <= 2 { continue; }
        let axis = (hi - lo).max_position();
        let mid = (a + b) / 2;
        order[a..b].select_nth_unstable_by((b - a) / 2, |x, y| { let c = |i: &u32| { let q = boxes[*i as usize]; q.0[axis] + q.1[axis] }; c(x).total_cmp(&c(y)) });
        let first = nodes.len() as u32;
        nodes.extend([Node { lo, hi, first: 0, count: 0 }, Node { lo, hi, first: 0, count: 0 }]);
        nodes[n].first = first;
        nodes[n].count = 0;
        stack.push((first as usize, a, mid));
        stack.push((first as usize + 1, mid, b));
    }
    (nodes, order)
}

fn enters(o: Vec3, inv: Vec3, n: &Node, far: f32) -> Option<f32> {
    let (a, b) = ((n.lo - o) * inv, (n.hi - o) * inv);
    let t0 = a.min(b).max_element().max(0.0);
    (t0 <= a.max(b).min_element().min(far) * 1.000001).then_some(t0)
}

impl World_ {
    /// Calls `f` for each thing a ray may meet, nearer ones first; `f` returns the new limit.
    fn walk(&self, o: Vec3, d: Vec3, far: f32, mut f: impl FnMut(usize, f32) -> f32) {
        if self.items.is_empty() { return; }
        let inv = d.recip();
        let mut far = far;
        let mut stack = [0u32; 48];
        let mut sp = 1;
        while sp > 0 {
            sp -= 1;
            let n = &self.nodes[stack[sp] as usize];
            if enters(o, inv, n, far).is_none() { continue; }
            if n.count > 0 {
                for i in n.first..n.first + n.count { far = f(i as usize, far); }
                if far <= 0.0 { return; }
                continue;
            }
            let (l, r) = (n.first, n.first + 1);
            match (enters(o, inv, &self.nodes[l as usize], far), enters(o, inv, &self.nodes[r as usize], far)) {
                (Some(a), Some(b)) => { let (near, later) = if a <= b { (l, r) } else { (r, l) }; stack[sp] = later; stack[sp + 1] = near; sp += 2; }
                (Some(_), None) => { stack[sp] = l; sp += 1; }
                (None, Some(_)) => { stack[sp] = r; sp += 1; }
                _ => {}
            }
        }
    }

    fn hit(&self, o: Vec3, d: Vec3, max: f32) -> Option<Hit> {
        let mut best = None;
        self.walk(o, d, max, |i, far| {
            let p = &self.items[i];
            match p.shape.bvh.raycast(p.inv.transform_point3(o), p.inv.transform_vector3(d), far) { Some(h) => { let t = h.t; best = Some((i, h)); t } None => far }
        });
        let (i, h) = best?;
        let p = &self.items[i];
        let normal = Vec3::from(p.turn * Vec3A::from(h.normal)).normalize_or(-d);
        let (m, tint) = p.shape.tri[h.tri as usize];
        let s = &p.surf[m as usize];
        Some(Hit { t: h.t, normal, surf: (normal.dot(d) < 0.0).then(|| (s.albedo * tint, s.glow * tint)), aimed: p.aimed })
    }

    fn blocked(&self, o: Vec3, d: Vec3, max: f32) -> bool {
        let mut yes = false;
        self.walk(o, d, max, |i, far| {
            let p = &self.items[i];
            if p.shape.bvh.occluded(p.inv.transform_point3(o), p.inv.transform_vector3(d), far) { yes = true; return 0.0; }
            far
        });
        yes
    }

    fn sky(&self, d: Vec3) -> Vec3 {
        if self.sky.0.is_empty() { return Vec3::ZERO; }
        crate::ibl::lookup(&self.sky.0, self.sky.1, vec3(d.x, d.y, -d.z)) * self.ambient
    }

    fn direct(&self, p: Vec3, n: Vec3, rng: &mut Rng) -> Vec3 {
        let mut out = Vec3::ZERO;
        let c = n.dot(self.sun_dir);
        if c > 0.0 && self.sun.max_element() > 0.0 && !self.blocked(p, self.sun_dir, 1000.0) { out += self.sun * c; }
        if let Some((to, e)) = gi::pick_lamp(&self.lamps, p, n, rng) {
            let d = to.length();
            if !self.blocked(p, to / d, d - 0.03) { out += e; }
        }
        if let Some((d, l)) = self.aim(p, Some(n), rng) { out += l * n.dot(d).max(0.0); }
        out
    }

    /// Light from one glowing thing, as if it came from a single direction: divided by pi, and corrected
    /// for the choice of thing and spot.
    fn aim(&self, p: Vec3, n: Option<Vec3>, rng: &mut Rng) -> Option<(Vec3, Vec3)> {
        let mut total = 0.0;
        let mut pick: Option<(&Glow, f32)> = None;
        for g in &self.glows {
            let to = g.center - p;
            if n.is_some_and(|n| to.dot(n) < -g.radius) { continue; }
            let k = g.power / to.length_squared().max(g.radius * g.radius * 0.5 + 0.01);
            total += k;
            if rng.f32() * total < k { pick = Some((g, k)); }
        }
        let (g, k) = pick?;
        let area = g.tris.last()?.2;
        let t = &g.tris[g.tris.partition_point(|t| t.2 < rng.f32() * area).min(g.tris.len() - 1)];
        let (mut u, mut v) = (rng.f32(), rng.f32());
        if u + v > 1.0 { (u, v) = (1.0 - u, 1.0 - v); }
        let [a, b, c] = t.0;
        let to = a + (b - a) * u + (c - a) * v - p;
        let d2 = to.length_squared().max(0.02);
        let d = to / d2.sqrt();
        let face = (b - a).cross(c - a).normalize_or_zero().dot(-d);
        if face <= 0.0 || n.is_some_and(|n| n.dot(d) <= 0.0) || self.blocked(p, d, d2.sqrt() - 0.03) { return None; }
        Some((d, (t.1 * (face * area / d2 * std::f32::consts::FRAC_1_PI * total / k)).min(Vec3::splat(20.0))))
    }
}

// ---------------------------------------------------------------- the grids

struct Grid {
    cell: f32,
    /// Lowest corner, counted in cells from the world's origin.
    at: IVec3,
    val: Vec<[Vec3; 6]>,
    n: Vec<u16>,
    /// Whether the point is in the open rather than inside something.
    open: Vec<bool>,
    /// How far it is to what stands in the way, in cells, toward each of the six sides.
    far: Vec<[f32; 6]>,
    /// 1 with nothing but sky straight above, 0 under a roof. Rain and snow need it.
    roof: Vec<f32>,
}

fn slot(c: IVec3) -> usize {
    let r = c.rem_euclid(ivec3(NX as i32, NY as i32, NZ as i32)).as_uvec3();
    r.x as usize + NX * (r.y as usize + NY * r.z as usize)
}

impl Grid {
    fn new(cell: f32) -> Grid {
        Grid { cell, at: IVec3::MIN / 4, val: vec![[Vec3::ZERO; 6]; COUNT], n: vec![0; COUNT], open: vec![true; COUNT], far: vec![[2.0; 6]; COUNT], roof: vec![1.0; COUNT] }
    }
    fn half() -> IVec3 {
        ivec3(NX as i32, NY as i32, NZ as i32) / 2
    }
    fn center(&self) -> Vec3 {
        (self.at + Self::half()).as_vec3() * self.cell
    }
    fn point(&self, c: IVec3) -> Vec3 {
        (c.as_vec3() + 0.5) * self.cell
    }
    /// The cell a slot stands for at present.
    fn cell_of(&self, i: usize) -> IVec3 {
        let n = ivec3(NX as i32, NY as i32, NZ as i32);
        let s = ivec3((i % NX) as i32, (i / NX % NY) as i32, (i / NX / NY) as i32);
        self.at + (s - self.at).rem_euclid(n)
    }
    /// Follows the camera. Only cells that come into range start anew.
    fn follow(&mut self, eye: Vec3) {
        // A coarse stride keeps small movements from shifting anything.
        let stride = 4;
        let want = ((eye / (self.cell * stride as f32)).round().as_ivec3() * stride) - Self::half();
        if want == self.at { return; }
        let n = ivec3(NX as i32, NY as i32, NZ as i32);
        let old = self.at;
        self.at = want;
        for i in 0..COUNT {
            let c = self.cell_of(i);
            if c.cmplt(old).any() || c.cmpge(old + n).any() { self.n[i] = 0; self.val[i] = [Vec3::ZERO; 6]; self.open[i] = true; self.far[i] = [2.0; 6]; self.roof[i] = 1.0; }
        }
    }
    /// Whether a point has a clear way to a place `d` cells from it.
    fn sees(&self, i: usize, d: Vec3) -> f32 {
        let f = &self.far[i];
        (0..3).map(|a| ((f[a * 2 + (d[a] > 0.0) as usize] - d[a].abs()) * 8.0 + 1.0).clamp(0.0, 1.0)).product()
    }
    /// Light arriving at a surface, or nothing outside the grid or where no point is in the open.
    fn light(&self, p: Vec3, n: Vec3) -> Option<Vec3> {
        let q = (p + n * self.cell * 0.5) / self.cell - 0.5;
        let b = q.floor();
        let f = q - b;
        let b = b.as_ivec3();
        if b.cmplt(self.at).any() || (b + 1).cmpge(self.at + ivec3(NX as i32, NY as i32, NZ as i32)).any() { return None; }
        let (mut sum, mut weight) = (Vec3::ZERO, 0.0);
        let nn = n * n;
        let side = [(n.x > 0.0) as usize, 2 + (n.y > 0.0) as usize, 4 + (n.z > 0.0) as usize];
        for k in 0..8 {
            let o = ivec3(k & 1, k >> 1 & 1, k >> 2);
            let i = slot(b + o);
            if !self.open[i] || self.n[i] == 0 { continue; }
            let d = f - o.as_vec3();
            let w = 1.0 - d.abs();
            let w = w.x * w.y * w.z * self.sees(i, d);
            if w <= 0.0 { continue; }
            let v = &self.val[i];
            sum += (v[side[0]] * nn.x + v[side[1]] * nn.y + v[side[2]] * nn.z) * w;
            weight += w;
        }
        // In range but out of sight of every point: dark, not lit by the sky.
        Some(if weight > 0.02 { sum / weight } else { Vec3::NAN })
    }
}

struct Worker {
    shapes: HashMap<(usize, u64), Arc<Shape>>,
    grids: [Grid; 2],
    seen: HashMap<u64, (Affine3A, Vec3, Vec3)>,
    lamps: Vec<u64>,
    light: u64,
    pass: u32,
    /// The sky's own light from six sides, to compare reflections with.
    sky_cube: [Vec3; 6],
    mirror: Mirror,
    eye: Vec3,
}

fn simplify(g: &Geo) -> Geo {
    if g.tri_count() > 1500 { g.simplify((2500.0 / g.tri_count() as f32).clamp(0.03, 0.4), 0.02, false) } else { g.clone() }
}

fn shape(g: &Geo, solid: u64, model: Option<Arc<Model>>) -> Shape {
    let mut g = simplify(g);
    let keep: Vec<usize> = (0..g.tri_count()).filter(|t| solid >> (g.tri_mat[*t] as u64).min(63) & 1 == 1).collect();
    let tri = keep.iter().map(|t| { let c = |k: usize| g.col[g.idx[t * 3 + k] as usize].truncate(); (g.tri_mat[*t] as u16, ((c(0) + c(1) + c(2)) / 3.0).min(Vec3::ONE)) }).collect();
    let idx = keep.iter().flat_map(|t| [g.idx[t * 3], g.idx[t * 3 + 1], g.idx[t * 3 + 2]]).collect();
    g.tri_mat = keep.iter().map(|t| g.tri_mat[*t]).collect();
    g.idx = idx;
    Shape { bvh: Bvh::new(&g), tri, _model: model }
}

impl Worker {
    fn new(cell: f32) -> Worker {
        Worker { shapes: HashMap::new(), grids: [Grid::new(cell), Grid::new(cell * STEP)], seen: HashMap::new(), lamps: vec![], light: 0, pass: 0, sky_cube: [Vec3::ZERO; 6], mirror: Mirror { at: Vec3::MAX, sum: vec![], n: 0, cube: None, since: 0 }, eye: Vec3::ZERO }
    }

    /// Takes over a new state of the scene and marks what it can have changed.
    fn take(&mut self, s: Snapshot) -> World_ {
        if s.fresh || self.grids[0].cell != s.cell { *self = Worker::new(s.cell); }
        let name = |t: &Thing| (t.model.as_ref().map(|m| Arc::as_ptr(m) as usize).or(t.made.as_ref().map(|m| Arc::as_ptr(m) as usize)).unwrap_or(0), t.solid);
        let missing: Vec<&Thing> = { let mut seen = std::collections::HashSet::new(); s.things.iter().filter(|t| !self.shapes.contains_key(&name(t)) && seen.insert(name(t))).collect() };
        let new: Vec<_> = missing.par_iter().map(|t| (name(t), Arc::new(shape(t.model.as_ref().map(|m| &*m.geo).or(t.made.as_deref()).unwrap(), t.solid, t.model.clone())))).collect();
        self.shapes.extend(new);
        // Light can only have changed near what moved, or everywhere if the sun or sky did.
        let mut spots: Vec<(Vec3, Vec3)> = Vec::new();
        let mut now = HashMap::with_capacity(s.things.len());
        for t in &s.things {
            match self.seen.remove(&t.id) {
                Some((tf, lo, hi)) => if !tf.abs_diff_eq(t.tf, 0.002) { spots.push((lo.min(t.lo), hi.max(t.hi))); },
                None => spots.push((t.lo, t.hi)),
            }
            now.insert(t.id, (t.tf, t.lo, t.hi));
        }
        spots.extend(self.seen.values().map(|x| (x.1, x.2)));
        self.seen = now;
        let lamp = |l: &Lamp| { let mut h = std::hash::DefaultHasher::new(); (l.pos * 50.0).round().as_ivec3().hash(&mut h); (l.power * 200.0).round().as_ivec3().hash(&mut h); (l.dir * 100.0).round().as_ivec3().hash(&mut h); h.finish() };
        let lamps: Vec<u64> = s.lamps.iter().map(lamp).collect();
        for (l, k) in s.lamps.iter().zip(&lamps) { if !self.lamps.contains(k) { spots.push((l.pos - l.range, l.pos + l.range)); } }
        // Where a lamp went out is not known any more, so its light fades out everywhere.
        let gone = self.lamps.iter().any(|k| !lamps.contains(k));
        self.lamps = lamps;
        let light = { let mut h = std::hash::DefaultHasher::new(); (s.sun * 100.0).round().as_ivec3().hash(&mut h); (s.sun_dir * 200.0).round().as_ivec3().hash(&mut h); (Arc::as_ptr(&s.sky) as usize, (s.ambient * 100.0) as i32).hash(&mut h); h.finish() };
        let all = gone || light != self.light || spots.len() > 400;
        self.light = light;
        // What the mirror showed fades into what is there now.
        if all || !spots.is_empty() { self.mirror.n = self.mirror.n.min(if all { 1 } else { 4 }); self.mirror.since = 0; }
        for g in &mut self.grids {
            let near = g.cell * 6.0;
            for i in 0..COUNT {
                if g.n[i] <= 6 { continue; }
                let p = g.point(g.cell_of(i));
                if all || spots.iter().any(|(lo, hi)| p.cmpge(*lo - near).all() && p.cmple(*hi + near).all()) { g.n[i] = 6; }
            }
        }
        let boxes: Vec<(Vec3, Vec3)> = s.things.iter().map(|t| (t.lo, t.hi)).collect();
        let (nodes, order) = tree(&boxes);
        let mut glows = Vec::new();
        let items = order.iter().map(|i| {
            let t = &s.things[*i as usize];
            let inv = t.tf.inverse();
            let turn = Mat3A::from(inv.matrix3).transpose() * t.tf.matrix3.determinant().signum();
            let shape = self.shapes[&name(t)].clone();
            let mut g = Glow { center: (t.lo + t.hi) * 0.5, radius: (t.hi - t.lo).length() * 0.5, tris: vec![], power: 0.0 };
            if t.surf.iter().any(|s| s.glow.max_element() > 0.02) {
                let mut area = 0.0;
                for (k, id) in shape.bvh.triangles() {
                    let (m, tint) = shape.tri[id as usize];
                    let l = t.surf[m as usize].glow * tint;
                    if l.max_element() <= 0.02 { continue; }
                    let mut k = k.map(|p| t.tf.transform_point3(p));
                    if t.tf.matrix3.determinant() < 0.0 { k.swap(1, 2); }
                    let a = (k[1] - k[0]).cross(k[2] - k[0]).length() * 0.5;
                    area += a;
                    g.power += a * l.element_sum() / 3.0;
                    g.tris.push((k, l, area));
                }
            }
            let aimed = !g.tris.is_empty();
            if aimed { glows.push(g); }
            Placed { inv, turn, shape, surf: t.surf.clone(), aimed }
        }).collect();
        for g in &mut self.grids { g.follow(s.eye); }
        self.eye = s.eye;
        self.mirror.n = self.mirror.n.min(2);
        let w = World_ { nodes, items, glows, lamps: s.lamps, sun: s.sun, sun_dir: s.sun_dir, sky: s.sky, ambient: s.ambient };
        for (f, a) in AXES.iter().enumerate() {
            let (mut sum, mut k) = (Vec3::ZERO, 0.0);
            for i in 0..256 { let d = ball(i, 256); let c = d.dot(*a); if c > 0.0 { sum += w.sky(d) * c; k += c; } }
            self.sky_cube[f] = sum / k;
        }
        w
    }

    fn light(&self, w: &World_, p: Vec3, n: Vec3) -> Vec3 {
        let fine = self.grids[0].light(p, n);
        if let Some(l) = fine && l.is_finite() { return l; }
        if let Some(l) = self.grids[1].light(p, n) && (l.is_finite() || fine.is_some()) { return if l.is_finite() { l } else { Vec3::ZERO }; }
        if fine.is_some() { return Vec3::ZERO; }
        let (nn, c) = (n * n, &self.sky_cube);
        let _ = w;
        c[(n.x > 0.0) as usize] * nn.x + c[2 + (n.y > 0.0) as usize] * nn.y + c[4 + (n.z > 0.0) as usize] * nn.z
    }

    /// One more round of rays from every point.
    fn pass(&mut self, w: &World_) {
        self.pass += 1;
        let mut r = Rng::new(self.pass as u64 * 9173 + 5);
        let turn = Mat3::from_quat(Quat::from_euler(EulerRot::XYZ, r.f32() * 6.3, r.f32() * 6.3, r.f32() * 6.3));
        for k in 0..2 {
            let me = &*self;
            let g = &me.grids[k];
            let new: Vec<([Vec3; 6], bool, [f32; 6], bool)> = (0..COUNT).into_par_iter().with_min_len(64).map(|i| {
                let p = g.point(g.cell_of(i));
                // Points that have just come into view start with a better guess.
                let rays = if g.n[i] == 0 { RAYS * 3 } else { RAYS };
                let mut rng = Rng::new((me.pass as u64) << 32 | i as u64);
                let (mut sum, mut weight, mut behind) = ([Vec3::ZERO; 6], [0f32; 6], 0);
                let (mut far, mut near) = ([0f32; 6], [0f32; 6]);
                for j in 0..rays {
                    let d = turn * ball(j, rays);
                    let hit = w.hit(p, d, 400.0);
                    let t = hit.as_ref().map_or(f32::INFINITY, |h| h.t) / g.cell;
                    for (f, a) in AXES.iter().enumerate() { let c = d.dot(*a); if c > 0.6 { far[f] += (t * c).min(2.0) * c; near[f] += c; } }
                    let l = match hit {
                        None => w.sky(d),
                        Some(Hit { surf: None, .. }) => { behind += 1; Vec3::ZERO }
                        Some(Hit { t, normal, surf: Some((albedo, glow)), aimed }) => {
                            let glow = if aimed { Vec3::ZERO } else { glow };
                            let q = p + d * t + normal * 0.005;
                            glow.min(Vec3::splat(10.0)) + albedo * (w.direct(q, normal, &mut rng) + me.light(w, q, normal))
                        }
                    };
                    let l = l.min(Vec3::splat(8.0));
                    for (f, a) in AXES.iter().enumerate() { let c = d.dot(*a); if c > 0.0 { sum[f] += l * c; weight[f] += c; } }
                }
                for f in 0..6 { sum[f] /= weight[f].max(1e-4); }
                if !w.glows.is_empty() {
                    let n = rays / 4;
                    for _ in 0..n { if let Some((d, l)) = w.aim(p, None, &mut rng) { for (f, a) in AXES.iter().enumerate() { sum[f] += l * d.dot(*a).max(0.0) / n as f32; } } }
                }
                for f in 0..6 { far[f] = if near[f] > 0.0 { far[f] / near[f] } else { 2.0 }; }
                let above = Vec3::new(rng.f32() - 0.5, 0.0, rng.f32() - 0.5) * g.cell;
                (sum, behind * 4 <= rays, far, w.hit(p + above, Vec3::Y, 200.0).is_none())
            }).collect();
            let g = &mut self.grids[k];
            for (i, (v, open, far, sky)) in new.into_iter().enumerate() {
                g.n[i] = (g.n[i] + 1).min(96);
                let a = 1.0 / g.n[i] as f32;
                for f in 0..6 { let o = g.val[i][f]; g.val[i][f] = o + (v[f] - o) * a; }
                for f in 0..6 { let o = g.far[i][f]; g.far[i][f] = o + (far[f] - o) * a; }
                g.roof[i] += (sky as u32 as f32 - g.roof[i]) * a;
                g.open[i] = open;
            }
        }
    }

    /// One more look around from the camera. Gives a finished picture now and then, as sharpening one for
    /// every roughness takes longer than the rays.
    fn reflect(&mut self, w: &World_) -> Option<(Image, Image)> {
        if self.mirror.sum.is_empty() || self.mirror.at.distance(self.eye) > 1.0 { self.mirror = Mirror { at: self.eye, sum: vec![Vec3::ZERO; 6 * SIDE * SIDE], n: 0, cube: self.mirror.cube, since: 0 }; }
        let (me, at) = (&*self, self.mirror.at);
        let new: Vec<Vec3> = (0..6 * SIDE * SIDE).into_par_iter().with_min_len(64).map(|i| {
            let mut rng = Rng::new((me.pass as u64) << 32 | 1 << 31 | i as u64);
            let t = |k: usize, j: f32| (k as f32 + j) / SIDE as f32 * 2.0 - 1.0;
            let d = crate::ibl::dir(i / (SIDE * SIDE), t(i % SIDE, rng.f32()), t(i / SIDE % SIDE, rng.f32()));
            let d = vec3(d.x, d.y, -d.z);
            match w.hit(at, d, 400.0) {
                None => w.sky(d),
                Some(Hit { surf: None, .. }) => Vec3::ZERO,
                Some(Hit { t, normal, surf: Some((albedo, glow)), .. }) => { let q = at + d * t + normal * 0.005; glow + albedo * (w.direct(q, normal, &mut rng) + me.light(w, q, normal)) }
            }.min(Vec3::splat(24.0))
        }).collect();
        let m = &mut self.mirror;
        m.n += 1;
        m.since += 1;
        let a = 1.0 / m.n as f32;
        for (o, v) in m.sum.iter_mut().zip(&new) { *o += (*v - *o) * a; }
        if ![3, 8, 20, 40].contains(&m.since) { return None; }
        let raw: Vec<u8> = m.sum.iter().flat_map(|v| half(*v, 1.0)).collect();
        let mut cube = [Vec3::ZERO; 6];
        for (f, a) in AXES.iter().enumerate() {
            let (mut sum, mut k) = (Vec3::ZERO, 0.0);
            for i in 0..256 { let d = ball(i, 256); let c = d.dot(*a); if c > 0.0 { sum += crate::ibl::lookup(&m.sum, SIDE, vec3(d.x, d.y, -d.z)) * c; k += c; } }
            cube[f] = sum / k;
        }
        m.cube = Some(cube);
        Some(crate::ibl::filter(&raw, SIDE))
    }

    /// Both grids and what the shader needs to find its way in them, as one picture.
    fn picture(&self, mirror: Option<(Image, Image)>) -> Out {
        let dim = uvec3(NX as u32, NY as u32 * 2, LAYERS as u32);
        let mut data = vec![0u8; (dim.x * dim.y * dim.z) as usize * 8];
        let layer = (dim.x * dim.y) as usize * 8;
        data.par_chunks_mut(layer).enumerate().for_each(|(z, out)| {
            if z == LAYERS - 1 { return; }
            if z >= NZ * 6 {
                // The way to the walls, two sides to a number.
                let (g, z) = (&self.grids[(z - NZ * 6) / NZ], z % NZ);
                for y in 0..NY { for x in 0..NX {
                    let i = slot(g.at + ivec3(x as i32, y as i32, z as i32));
                    let q = |f: usize| (g.far[i][f].clamp(0.0, 1.0) * 31.0).round();
                    let o = (x + y * NX) * 8;
                    out[o..o + 8].copy_from_slice(&half(vec3(q(0) + 32.0 * q(1), q(2) + 32.0 * q(3), q(4) + 32.0 * q(5)), if g.open[i] && g.n[i] > 0 { 0.25 + 0.75 * g.roof[i] } else { 0.0 }));
                } }
                return;
            }
            let (g, z) = (&self.grids[z / (NZ * 3)], z % (NZ * 3));
            let (axis, z) = (z / NZ, z % NZ);
            for y in 0..NY * 2 {
                for x in 0..NX {
                    let i = slot(g.at + ivec3(x as i32, (y % NY) as i32, z as i32));
                    // The upper half looks along the negative direction, as in Bevy's own volumes.
                    let v = g.val[i][axis * 2 + (y < NY) as usize];
                    let w = (g.open[i] && g.n[i] > 0) as u32 as f32;
                    let o = (x + y * NX) * 8;
                    out[o..o + 8].copy_from_slice(&half(v * w, w));
                }
            }
        });
        let (fine, wide) = (&self.grids[0], &self.grids[1]);
        let mut put = |i: usize, v: Vec3, w: f32| { let o = layer * (LAYERS - 1) + i * 8; data[o..o + 8].copy_from_slice(&half(v, w)); };
        put(0, fine.center() - wide.center(), fine.cell);
        put(1, Vec3::ZERO, wide.cell);
        for (i, c) in self.sky_cube.iter().enumerate() { put(2 + i, *c, 1.0); }
        for (i, c) in self.mirror.cube.unwrap_or(self.sky_cube).iter().enumerate() { put(8 + i, *c, 1.0); }
        let n = vec3(NX as f32, NY as f32, NZ as f32);
        Out { data, center: wide.center(), size: n * wide.cell, near: (fine.center(), n * fine.cell), mirror }
    }
}

fn half(v: Vec3, w: f32) -> [u8; 8] {
    let h = |v: f32| crate::ibl::half(v).to_le_bytes();
    let (r, g, b, a) = (h(v.x), h(v.y), h(v.z), h(w));
    [r[0], r[1], g[0], g[1], b[0], b[1], a[0], a[1]]
}

/// Directions spread evenly over a sphere.
fn ball(i: usize, n: usize) -> Vec3 {
    let z = 1.0 - (2.0 * i as f32 + 1.0) / n as f32;
    let (s, c) = (i as f32 * 2.399_963_2).sin_cos();
    let r = (1.0 - z * z).max(0.0).sqrt();
    vec3(r * c, z, r * s)
}

fn work(rx: mpsc::Receiver<Snapshot>, shared: Arc<Shared>) {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    // The game itself needs cores too.
    let Ok(pool) = rayon::ThreadPoolBuilder::new().num_threads((cores / 2).max(1)).thread_name(|i| format!("light {i}")).build() else { return };
    let mut me: Option<Worker> = None;
    let mut world: Option<World_> = None;
    let mut left = 0u32;
    loop {
        // Asleep while nothing changes.
        let first = if left == 0 { match rx.recv() { Ok(s) => Some(s), Err(_) => return } } else { None };
        let mut fresh = false;
        let mut last = first;
        loop { match rx.try_recv() { Ok(s) => { fresh |= last.as_ref().is_some_and(|l| l.fresh); last = Some(s); } Err(mpsc::TryRecvError::Disconnected) => return, Err(_) => break } }
        if let Some(mut s) = last {
            s.fresh |= fresh;
            let v = s.version;
            let m = me.get_or_insert_with(|| Worker::new(s.cell));
            world = Some(pool.install(|| m.take(s)));
            left = CALM;
            shared.passes.store(0, Relaxed);
            shared.version.store(v, Relaxed);
        }
        let (Some(m), Some(w)) = (&mut me, &world) else { continue };
        let mut out = pool.install(|| { m.pass(w); let r = m.reflect(w); m.picture(r) });
        let mut slot = shared.out.lock().unwrap();
        // A picture nobody has fetched yet must not take its reflections with it.
        if out.mirror.is_none() { out.mirror = slot.take().and_then(|o| o.mirror); }
        *slot = Some(out);
        drop(slot);
        shared.passes.fetch_add(1, Relaxed);
        left -= 1;
    }
}

// ---------------------------------------------------------------- the game's side

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, drive.after(bevy::transform::TransformSystems::Propagate));
}

/// Forgets the scene, when another one is loaded.
pub fn unload(w: &mut World) {
    w.remove_resource::<Live>();
}

fn drive(w: &mut World) {
    if w.get_non_send::<crate::script::Vm>().is_none() { return; }
    // Baked light is better where it exists, and nobody sees a scene whose camera is off.
    let baked = w.query::<&IrradianceVolume>().iter(w).any(|v| v.intensity > 0.0);
    let on = w.resource::<EnvState>().env.gi && !baked;
    if on && w.query_filtered::<&Camera, With<MainCamera>>().iter(w).all(|c| !c.is_active) { return; }
    if !on {
        if let Some(l) = w.remove_resource::<Live>() { for e in [l.probe, l.mirror] { if let Ok(e) = w.get_entity_mut(e) { e.despawn(); } } }
        return;
    }
    if w.get_resource::<Live>().is_none() {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Shared { out: Mutex::new(None), version: AtomicU64::new(0), passes: AtomicU32::new(0) });
        let s = shared.clone();
        if std::thread::Builder::new().name("light".into()).spawn(move || work(rx, s)).is_err() { return; }
        let blank = picture(vec![0u8; NX * NY * 2 * LAYERS * 8]);
        let h = w.resource_mut::<Assets<Image>>().add(blank);
        // Its brightness is negative so that the shader knows it from a baked volume and reads it in its own way.
        let probe = w.spawn((Owned, Name::new("live light"), LightProbe::default(), IrradianceVolume { voxels: h, intensity: -env::white(), ..default() }, Transform::default(), Visibility::default())).id();
        let mirror = w.spawn((Owned, Name::new("live reflections"), Transform::from_translation(Vec3::splat(1e9)), Visibility::default())).id();
        w.insert_resource(Live { tx, shared, probe, mirror, key: 0, version: 0, last: Instant::now() - Duration::from_secs(9), sky: None, ground: None, placed: HashMap::new(), fresh: true });
    }
    show(w);
    if w.resource::<Live>().last.elapsed() < Duration::from_millis(80) { return; }
    observe(w);
}

fn picture(data: Vec<u8>) -> Image {
    let mut im = Image::new(Extent3d { width: NX as u32, height: NY as u32 * 2, depth_or_array_layers: LAYERS as u32 }, TextureDimension::D3, data, TextureFormat::Rgba16Float, bevy::asset::RenderAssetUsages::RENDER_WORLD);
    im.sampler = bevy::image::ImageSampler::linear();
    im
}

/// Puts the newest light into the picture the shaders read.
fn show(w: &mut World) {
    let l = w.resource::<Live>();
    let (probe, mirror) = (l.probe, l.mirror);
    let Some(o) = l.shared.out.lock().unwrap().take() else { return };
    let Some(h) = w.get::<IrradianceVolume>(probe).map(|v| v.voxels.clone()) else { return };
    let _ = w.resource_mut::<Assets<Image>>().insert(&h, picture(o.data));
    let t = Transform::from_translation(o.center).with_scale(o.size);
    if w.get::<Transform>(probe) != Some(&t) { w.entity_mut(probe).insert((t, GlobalTransform::from(t))); }
    let k = w.resource::<EnvState>().env.gi_boost;
    if let Some((soft, sharp)) = o.mirror {
        let mut im = w.resource_mut::<Assets<Image>>();
        let light = EnvironmentMapLight { diffuse_map: im.add(soft), specular_map: im.add(sharp), intensity: env::white() * k, ..default() };
        if let Ok(mut e) = w.get_entity_mut(mirror) { e.insert((LightProbe { falloff: Vec3::splat(0.15), ..default() }, bevy::light::ParallaxCorrection::None, light)); }
    }
    let t = Transform::from_translation(o.near.0).with_scale(o.near.1);
    if w.get::<EnvironmentMapLight>(mirror).is_some() && w.get::<Transform>(mirror) != Some(&t) { w.entity_mut(mirror).insert((t, GlobalTransform::from(t))); }
    if let Some(mut v) = w.get_mut::<IrradianceVolume>(probe) { let i = -env::white() * k; if v.intensity != i { v.intensity = i; } }
}

/// Looks at the scene and tells the worker if anything that matters is different.
fn observe(w: &mut World) {
    let e = w.resource::<EnvState>().env.under_clouds();
    let Some(eye) = w.query_filtered::<&Transform, With<MainCamera>>().iter(w).next().map(|t| t.translation) else { return };
    let reach = vec3(NX as f32, NY as f32, NZ as f32) * e.gi_cell * STEP * 0.5 + 40.0;
    let (lo, hi) = (eye - reach, eye + reach);
    let list: Vec<(Entity, Arc<Model>, Affine3A, bool)> = w.query::<(Entity, &ModelRef, &GlobalTransform, &InheritedVisibility)>().iter(w).filter(|x| x.3.get() && x.1.model.skeleton.is_none()).map(|(e, m, t, _)| (e, m.model.clone(), t.affine(), true)).collect();
    let lua = w.non_send::<crate::script::Vm>().lua.clone();
    let mut h = std::hash::DefaultHasher::new();
    let mut things = Vec::new();
    let old = std::mem::take(&mut w.resource_mut::<Live>().placed);
    let mut placed = HashMap::with_capacity(old.len());
    for (id, model, tf, _) in list {
        let (c, x) = ((model.min + model.max) * 0.5, (model.max - model.min) * 0.5);
        let m = tf.matrix3;
        let (c, x) = (tf.transform_point3(c), Vec3::from(m.x_axis.abs() * x.x + m.y_axis.abs() * x.y + m.z_axis.abs() * x.z));
        let (a, b) = (c - x, c + x);
        // Pebbles and blades of grass change nothing one could see.
        if a.cmpgt(hi).any() || b.cmplt(lo).any() || x.length() < e.gi_cell * 0.12 { continue; }
        let ptr = Arc::as_ptr(&model) as usize;
        let lit = match w.get::<Lit>(id) { Some(l) if l.model == ptr => l.clone(), _ => {
            let Some(l) = lit(w, &lua, id, &model) else { continue };
            w.entity_mut(id).insert(l.clone());
            l
        } };
        if lit.solid == 0 || tf.matrix3.determinant().abs() < 1e-9 { continue; }
        // What only trembles, such as a parked car on its springs, has not moved.
        let tf = match old.get(&id.to_bits()) { Some(o) if o.abs_diff_eq(tf, 0.008) => *o, _ => tf };
        placed.insert(id.to_bits(), tf);
        (id.to_bits(), ptr, Arc::as_ptr(&lit.surf) as usize).hash(&mut h);
        for v in [tf.translation, tf.matrix3.x_axis, tf.matrix3.y_axis, tf.matrix3.z_axis] { (Vec3::from(v) * 200.0).round().as_ivec3().hash(&mut h); }
        things.push(Thing { id: id.to_bits(), model: Some(model), made: None, tf: tf.into(), surf: lit.surf, solid: lit.solid, lo: a.into(), hi: b.into() });
    }
    // The ground, as far as its heights are at hand.
    if let Some(t) = w.get_resource::<crate::terrain::Terrain>() {
        let k = t.patch_key(eye);
        if w.resource::<Live>().ground.as_ref().is_none_or(|g| g.0 != k) {
            let t = w.resource::<crate::terrain::Terrain>();
            let (g, name) = (t.patch(eye), t.material_id.clone());
            let s = gi::look_of(w, &lua, &name).map_or(Surface { key: 0, albedo: Vec3::splat(0.2), glow: Vec3::ZERO }, |x| x.0);
            w.resource_mut::<Live>().ground = Some((k, Arc::new(g), Arc::new(vec![s])));
        }
        let g = w.resource::<Live>().ground.clone().unwrap();
        if g.1.tri_count() > 0 {
            let (a, b) = g.1.bounds();
            g.0.hash(&mut h);
            things.push(Thing { id: u64::MAX, model: None, made: Some(g.1), tf: Affine3A::IDENTITY, surf: g.2, solid: 1, lo: a, hi: b });
        }
    }
    let lamps: Vec<Lamp> = gi::lamps(w, |_, _| true).into_iter().filter(|l| l.pos.cmpgt(lo - l.range).all() && l.pos.cmplt(hi + l.range).all()).collect();
    for l in &lamps { ((l.pos * 100.0).round().as_ivec3(), (l.power * 200.0).round().as_ivec3(), (l.dir * 100.0).round().as_ivec3()).hash(&mut h); }
    let sky = sky(w, &e);
    let sun = if e.sun_shadows || e.sun_intensity > 0.0 { e.sun_color * e.sunlight(255.0) * gi::unit() } else { Vec3::ZERO };
    ((sun * 100.0).round().as_ivec3(), (e.sun_dir() * 300.0).round().as_ivec3(), Arc::as_ptr(&sky) as usize, (e.ambient * 100.0) as i32, (e.gi_cell * 100.0) as i32).hash(&mut h);
    // The grids move in strides of four fine cells.
    (eye / (e.gi_cell * 4.0)).round().as_ivec3().hash(&mut h);
    let key = h.finish();
    let mut l = w.resource_mut::<Live>();
    l.last = Instant::now();
    l.placed = placed;
    if key == l.key { return; }
    l.key = key;
    l.version += 1;
    let fresh = std::mem::take(&mut l.fresh);
    let _ = l.tx.send(Snapshot { things, lamps, sun, sun_dir: e.sun_dir(), sky, ambient: e.ambient, eye, cell: e.gi_cell, version: l.version, fresh });
}

fn lit(w: &mut World, lua: &mlua::Lua, e: Entity, m: &Arc<Model>) -> Option<Lit> {
    let shown = crate::script::world_api::shown(w, e);
    let mut surf = Vec::new();
    let mut solid = 0u64;
    for (i, name) in m.geo.mats.iter().enumerate() {
        let (id, own) = shown.iter().find(|s| s.0 == *name).map_or((name.clone(), None), |s| (s.1.clone(), s.2));
        let (mut s, clear) = gi::look_of(w, lua, &id).ok()?;
        // Values set on this object alone.
        if let Some((color, glow)) = own { let sp = &w.resource::<crate::script::assets::Assets_>().mat_specs[&id]; if color != sp.color.truncate() { s.albedo = (color * sp.maps.average * sp.average).min(Vec3::splat(0.9)); } s.glow = glow; }
        if !clear { solid |= 1 << i.min(63); }
        surf.push(s);
    }
    Some(Lit { model: Arc::as_ptr(m) as usize, surf: Arc::new(surf), solid })
}

/// What the sky gives off, read back from the graphics card only when it has changed.
fn sky(w: &mut World, e: &env::Env) -> Arc<(Vec<Vec3>, usize)> {
    let mut h = std::hash::DefaultHasher::new();
    let el = e.sun_elevation;
    match &e.sky {
        SkyKind::Color(c) => (1, (*c * 200.0).round().as_ivec3()).hash(&mut h),
        SkyKind::Painted => format!("{:?}", (e.top, e.horizon, e.ground, &e.sky_code, &e.sky_functions, &e.sky_uniforms, (e.cloud_cover, e.cloud_scale, e.cloud_offset, e.cloud_color), e.sun_dir(), e.sun_color)).hash(&mut h),
        SkyKind::Atmosphere => (2, (el * 0.5).round() as i32).hash(&mut h),
    }
    let key = h.finish();
    if let Some((k, s)) = &w.resource::<Live>().sky && *k == key { return s.clone(); }
    let v = match &e.sky {
        SkyKind::Color(c) => (vec![*c; 6], 1),
        SkyKind::Painted => env::sky_pixels(w, &env::Env { stars: 0.0, ..e.clone() }, 16).unwrap_or((vec![e.horizon; 6], 1)),
        // The physical sky lives only on the graphics card; this is close to what it does to light.
        SkyKind::Atmosphere => {
            let day = ((el + 4.0) / 20.0).clamp(0.0, 1.0);
            let low = 1.0 - (el / 25.0).clamp(0.0, 1.0);
            let (top, rim) = (vec3(0.09, 0.22, 0.52) * day, vec3(0.42, 0.55, 0.70).lerp(vec3(0.75, 0.42, 0.22), low) * day);
            let n = 8;
            ((0..6 * n * n).map(|i| { let t = |k: usize| (k as f32 + 0.5) / n as f32 * 2.0 - 1.0; let d = crate::ibl::dir(i / (n * n), t(i % n), t(i / n % n)); if d.y < 0.0 { rim * 0.25 } else { rim.lerp(top, d.y.powf(0.5)) } }).collect(), n)
        }
    };
    let s = Arc::new(v);
    w.resource_mut::<Live>().sky = Some((key, s.clone()));
    s
}

/// Waits until the light has mostly settled, for pictures taken without a running game.
pub fn settle(w: &mut World) {
    if !w.resource::<EnvState>().env.gi || w.get_non_send::<crate::script::Vm>().is_none() { return; }
    drive(w);
    if w.get_resource::<Live>().is_none() { return; }
    if w.resource::<Live>().last.elapsed() > Duration::from_millis(1) { observe(w); }
    let enough = if w.resource::<EnvState>().fast { 8 } else { 14 };
    let start = Instant::now();
    loop {
        let l = w.resource::<Live>();
        let done = l.shared.version.load(Relaxed) >= l.version && l.shared.passes.load(Relaxed) >= enough;
        if done || start.elapsed() > Duration::from_secs(25) { break; }
        std::thread::sleep(Duration::from_millis(5));
    }
    show(w);
}

/// One line for people who want to know what it costs.
pub fn stats(w: &World) -> Option<String> {
    let l = w.get_resource::<Live>()?;
    Some(format!("live light: {} points, {} passes since the last change{}", COUNT * 2, l.shared.passes.load(Relaxed), if l.shared.passes.load(Relaxed) >= CALM { ", at rest" } else { "" }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(id: u64, at: Vec3, size: Vec3, albedo: Vec3, glow: Vec3) -> Thing {
        let g = Arc::new(ugeo::prims::cuboid(size, 0.0, 1, UVec3::ONE));
        Thing { id, model: None, made: Some(g), tf: Affine3A::from_translation(at), surf: Arc::new(vec![Surface { key: 0, albedo, glow }; 4]), solid: !0, lo: at - size * 0.5, hi: at + size * 0.5 }
    }

    /// A closed room: dark without a lamp, tinted by a red wall with one, open to the sky without a roof.
    #[test]
    fn a_room_is_lit_the_way_a_room_is() {
        let room = |roof: bool, lamp: f32| {
            let (g, n) = (Vec3::splat(0.6), Vec3::ZERO);
            let mut t = vec![wall(1, vec3(0.0, -0.25, 0.0), vec3(8.5, 0.5, 8.5), g, n), wall(2, vec3(-4.25, 2.0, 0.0), vec3(0.5, 5.0, 9.0), vec3(0.8, 0.05, 0.05), n), wall(3, vec3(4.25, 2.0, 0.0), vec3(0.5, 5.0, 9.0), g, n), wall(4, vec3(0.0, 2.0, -4.25), vec3(9.0, 5.0, 0.5), g, n), wall(5, vec3(0.0, 2.0, 4.25), vec3(9.0, 5.0, 0.5), g, n)];
            if roof { t.push(wall(6, vec3(0.0, 4.25, 0.0), vec3(9.0, 0.5, 9.0), g, n)); }
            let lamps = if lamp > 0.0 { vec![Lamp { pos: vec3(0.0, 2.0, 0.0), dir: Vec3::NEG_Y, power: Vec3::splat(lamp), range: 12.0, cone: Vec2::splat(-1.0) }] } else { vec![] };
            let mut w = Worker::new(1.0);
            let s = w.take(Snapshot { things: t, lamps, sun: Vec3::ZERO, sun_dir: Vec3::Y, sky: Arc::new((vec![Vec3::ONE; 6], 1)), ambient: 1.0, eye: vec3(0.0, 1.5, 0.0), cell: 1.0, version: 1, fresh: true });
            for _ in 0..6 { w.pass(&s); }
            move |p: Vec3, n: Vec3| w.light(&s, p, n)
        };
        let floor = vec3(0.0, 0.0, 0.0);
        assert!(room(true, 0.0)(floor, Vec3::Y).max_element() < 0.03, "a closed room without lamps is dark");
        assert!(room(false, 0.0)(floor, Vec3::Y).min_element() > 0.3, "sky comes in without a roof");
        let lit = room(true, 2.0);
        let (near, far) = (lit(vec3(-3.6, 0.0, 0.0), Vec3::Y), lit(vec3(3.6, 0.0, 0.0), Vec3::Y));
        assert!(near.x / near.y > far.x / far.y * 1.3, "the red wall colours the floor beside it: {near} {far}");
        assert!(lit(vec3(0.0, 1.0, 0.0), Vec3::Y).min_element() > 0.02);
    }

    #[test]
    fn grids_keep_what_stays_in_range() {
        let mut g = Grid::new(1.0);
        g.follow(Vec3::ZERO);
        for i in 0..COUNT { g.n[i] = 9; g.val[i] = [g.point(g.cell_of(i)); 6]; }
        g.follow(vec3(8.2, 0.0, 0.0));
        let kept = (0..COUNT).filter(|i| g.n[*i] == 9).count();
        assert_eq!(kept, COUNT * 3 / 4);
        for i in 0..COUNT { if g.n[i] == 9 { assert!(g.val[i][0].distance(g.point(g.cell_of(i))) < 1e-4); } }
    }
}
