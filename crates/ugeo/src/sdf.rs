//! Signed-distance sculpting. Shapes are expression trees evaluated in parallel with bounds pruning,
//! then turned into meshes by dual contouring, which keeps both smooth blends and crisp edges.
use crate::{Bvh, Geo, noise};
use glam::*;
use rayon::prelude::*;
use std::sync::Arc;

pub type DynField = Arc<dyn Fn(Vec3) -> f32 + Send + Sync>;

enum Node {
    Sphere(f32),
    Box(Vec3, f32),
    Cylinder(f32, f32, f32),
    Capsule(Vec3, Vec3, f32, f32),
    Torus(f32, f32),
    Cone(f32, f32, f32),
    Ellipsoid(Vec3),
    Plane(Vec3, f32),
    Octahedron(f32),
    Prism(u32, f32, f32),
    Gyroid(f32, f32),
    Extrude(Vec<Vec2>, f32),
    Revolve(Vec<Vec2>),
    Tube(Vec<(Vec3, f32)>),
    Mesh(Arc<Bvh>),
    Field(DynField),
    Union(Vec<Sdf>, f32),
    Sub(Sdf, Sdf, f32),
    Inter(Sdf, Sdf, f32),
    Morph(Sdf, Sdf, f32),
    Xf(Sdf, Affine3A, f32),
    Round(Sdf, f32),
    Shell(Sdf, f32),
    Elongate(Sdf, Vec3),
    Twist(Sdf, f32),
    Bend(Sdf, f32),
    Mirror(Sdf, BVec3),
    Repeat(Sdf, Vec3, IVec3),
    Radial(Sdf, u32),
    Noise { s: Sdf, amp: f32, freq: f32, oct: u32, seed: u32, kind: NoiseKind },
    Warp { s: Sdf, amp: f32, freq: f32, seed: u32 },
    Paint(Sdf, Vec4),
    Mat(Sdf, Arc<str>),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum NoiseKind {
    Fbm,
    Ridged,
    Cells,
}

/// A shape with conservative bounds and a Lipschitz estimate (how fast the field may change per metre).
#[derive(Clone)]
pub struct Sdf {
    n: Arc<Node>,
    lo: Vec3,
    hi: Vec3,
    lip: f32,
}

/// What a surface point looks like.
#[derive(Clone)]
struct Look {
    col: Vec4,
    mat: Option<Arc<str>>,
}

fn smin(a: f32, b: f32, k: f32) -> (f32, f32) {
    if k <= 0.0 {
        return if a < b { (a, 0.0) } else { (b, 1.0) };
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    let m = h * h * 0.5;
    let s = m * k * 0.5;
    if a < b { (a - s, m) } else { (b - s, 1.0 - m) }
}

fn box_dist(p: Vec3, lo: Vec3, hi: Vec3) -> f32 {
    (lo - p).max(p - hi).max(Vec3::ZERO).length()
}

fn polygon_dist(p: Vec2, v: &[Vec2]) -> f32 {
    let mut d = f32::INFINITY;
    let mut s = 1.0;
    let n = v.len();
    for i in 0..n {
        let j = (i + n - 1) % n;
        let (e, w) = (v[j] - v[i], p - v[i]);
        let b = w - e * (w.dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0);
        d = d.min(b.length_squared());
        let c = [p.y >= v[i].y, p.y < v[j].y, e.x * w.y > e.y * w.x];
        if c == [true; 3] || c == [false; 3] {
            s = -s;
        }
    }
    s * d.sqrt()
}

fn round_cone(p: Vec3, a: Vec3, b: Vec3, r1: f32, r2: f32) -> f32 {
    let ba = b - a;
    let l2 = ba.length_squared();
    let rr = r1 - r2;
    let a2 = l2 - rr * rr;
    if l2 < 1e-12 || a2 <= 0.0 {
        return (p.distance(a) - r1).min(p.distance(b) - r2);
    }
    let il2 = 1.0 / l2;
    let pa = p - a;
    let y = pa.dot(ba);
    let z = y - l2;
    let x2 = (pa * l2 - ba * y).length_squared();
    let (y2, z2) = (y * y * l2, z * z * l2);
    let k = rr.signum() * rr * rr * x2;
    if z.signum() * a2 * z2 > k {
        return (x2 + z2).sqrt() * il2 - r2;
    }
    if y.signum() * a2 * y2 < k {
        return (x2 + y2).sqrt() * il2 - r1;
    }
    ((x2 * a2 * il2).sqrt() + y * rr) * il2 - r1
}

impl Sdf {
    fn mk(n: Node, lo: Vec3, hi: Vec3, lip: f32) -> Self {
        Sdf { n: Arc::new(n), lo, hi, lip }
    }
    pub fn sphere(r: f32) -> Self {
        Self::mk(Node::Sphere(r), Vec3::splat(-r), Vec3::splat(r), 1.0)
    }
    pub fn cuboid(size: Vec3, round: f32) -> Self {
        let h = size * 0.5;
        Self::mk(Node::Box(h, round.clamp(0.0, h.min_element())), -h, h, 1.0)
    }
    pub fn cylinder(r: f32, h: f32, round: f32) -> Self {
        let e = vec3(r, h * 0.5, r);
        Self::mk(Node::Cylinder(r, h * 0.5, round.clamp(0.0, r.min(h * 0.5))), -e, e, 1.0)
    }
    /// Rounded cone between two points; the workhorse for limbs and branches.
    pub fn capsule(a: Vec3, b: Vec3, ra: f32, rb: f32) -> Self {
        Self::mk(Node::Capsule(a, b, ra, rb), (a - ra).min(b - rb), (a + ra).max(b + rb), 1.0)
    }
    pub fn torus(r: f32, tube: f32) -> Self {
        let e = vec3(r + tube, tube, r + tube);
        Self::mk(Node::Torus(r, tube), -e, e, 1.0)
    }
    pub fn cone(r_bottom: f32, r_top: f32, h: f32) -> Self {
        let r = r_bottom.max(r_top);
        let e = vec3(r, h * 0.5, r);
        Self::mk(Node::Cone(r_bottom, r_top, h * 0.5), -e, e, 1.0)
    }
    pub fn ellipsoid(r: Vec3) -> Self {
        Self::mk(Node::Ellipsoid(r), -r, r, (r.max_element() / r.min_element().max(1e-4)).min(4.0))
    }
    /// Solid half-space below the plane. Only useful inside other operations.
    pub fn plane(n: Vec3, d: f32) -> Self {
        Self::mk(Node::Plane(n.normalize_or(Vec3::Y), d), Vec3::splat(-1e6), Vec3::splat(1e6), 1.0)
    }
    pub fn octahedron(r: f32) -> Self {
        Self::mk(Node::Octahedron(r), Vec3::splat(-r), Vec3::splat(r), 1.0)
    }
    /// Regular prism along Y; `r` is the distance to the flat sides.
    pub fn prism(sides: u32, r: f32, h: f32) -> Self {
        let sides = sides.max(3);
        let o = r / (std::f32::consts::PI / sides as f32).cos();
        let e = vec3(o, h * 0.5, o);
        Self::mk(Node::Prism(sides, r, h * 0.5), -e, e, 1.0)
    }
    /// Endless organic lattice; intersect it with a shape.
    pub fn gyroid(cell: f32, thickness: f32) -> Self {
        Self::mk(Node::Gyroid(std::f32::consts::TAU / cell.max(1e-4), thickness), Vec3::splat(-1e6), Vec3::splat(1e6), 1.8)
    }
    pub fn extrude(outline: Vec<Vec2>, depth: f32) -> Self {
        let (a, b) = outline.iter().fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(a, b), p| (a.min(*p), b.max(*p)));
        Self::mk(Node::Extrude(outline, depth * 0.5), a.extend(-depth * 0.5), b.extend(depth * 0.5), 1.0)
    }
    /// Spins a closed `(radius, y)` outline around Y.
    pub fn revolve(outline: Vec<Vec2>) -> Self {
        let (a, b) = outline.iter().fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(a, b), p| (a.min(*p), b.max(*p)));
        Self::mk(Node::Revolve(outline), vec3(-b.x, a.y, -b.x), vec3(b.x, b.y, b.x), 1.0)
    }
    /// Smooth tube through points with a radius at each.
    pub fn tube(pts: Vec<(Vec3, f32)>) -> Self {
        let (lo, hi) = pts.iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), (p, r)| (a.min(*p - *r), b.max(*p + *r)));
        Self::mk(Node::Tube(pts), lo, hi, 1.0)
    }
    /// Turns a closed mesh into a sculptable field.
    pub fn mesh(g: &Geo) -> Self {
        let (lo, hi) = g.bounds();
        Self::mk(Node::Mesh(Arc::new(Bvh::new(g))), lo, hi, 1.0)
    }
    pub fn field(f: DynField, lo: Vec3, hi: Vec3, lip: f32) -> Self {
        Self::mk(Node::Field(f), lo, hi, lip.max(1.0))
    }

    pub fn union(list: Vec<Sdf>, k: f32) -> Self {
        // Flatten nested unions with the same blend so pruning sees every part.
        let mut flat = Vec::new();
        for s in list {
            match &*s.n {
                Node::Union(inner, k2) if *k2 == k && k == 0.0 => flat.extend(inner.iter().cloned()),
                _ => flat.push(s),
            }
        }
        let (lo, hi) = flat.iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), s| (a.min(s.lo), b.max(s.hi)));
        let lip = flat.iter().map(|s| s.lip).fold(1.0, f32::max);
        Self::mk(Node::Union(flat, k), lo - k * 0.25, hi + k * 0.25, lip)
    }
    pub fn subtract(self, o: Sdf, k: f32) -> Self {
        let (lo, hi, l) = (self.lo, self.hi, self.lip.max(o.lip));
        Self::mk(Node::Sub(self, o, k), lo, hi, l)
    }
    pub fn intersect(self, o: Sdf, k: f32) -> Self {
        let (lo, hi, l) = (self.lo.max(o.lo), self.hi.min(o.hi), self.lip.max(o.lip));
        Self::mk(Node::Inter(self, o, k), lo.min(hi), hi.max(lo), l)
    }
    pub fn morph(self, o: Sdf, t: f32) -> Self {
        let (lo, hi, l) = (self.lo.min(o.lo), self.hi.max(o.hi), self.lip.max(o.lip));
        Self::mk(Node::Morph(self, o, t), lo, hi, l)
    }
    /// Applies a transform. Non-uniform scale is allowed; distances are corrected conservatively.
    pub fn transform(self, m: Affine3A) -> Self {
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for i in 0..8 {
            let c = Vec3::select(BVec3::new(i & 1 != 0, i & 2 != 0, i & 4 != 0), self.hi, self.lo);
            let q = m.transform_point3(c);
            lo = lo.min(q);
            hi = hi.max(q);
        }
        let ax = [m.matrix3.x_axis.length(), m.matrix3.y_axis.length(), m.matrix3.z_axis.length()];
        let (smin, smax) = (ax[0].min(ax[1]).min(ax[2]).max(1e-6), ax[0].max(ax[1]).max(ax[2]));
        let lip = self.lip * (smax / smin).max(1.0);
        Self::mk(Node::Xf(self, m.inverse(), smin), lo, hi, lip)
    }
    pub fn round(self, r: f32) -> Self {
        let (lo, hi, l) = (self.lo - r, self.hi + r, self.lip);
        Self::mk(Node::Round(self, r), lo, hi, l)
    }
    /// Hollows the shape to a wall of the given thickness centred on its surface.
    pub fn shell(self, t: f32) -> Self {
        let (lo, hi, l) = (self.lo - t * 0.5, self.hi + t * 0.5, self.lip);
        Self::mk(Node::Shell(self, t * 0.5), lo, hi, l)
    }
    pub fn elongate(self, h: Vec3) -> Self {
        let (lo, hi, l) = (self.lo - h, self.hi + h, self.lip);
        Self::mk(Node::Elongate(self, h), lo, hi, l)
    }
    /// Twist around Y in degrees per metre.
    pub fn twist(self, deg: f32) -> Self {
        let k = deg.to_radians();
        let r = self.lo.abs().max(self.hi.abs());
        let r = vec2(r.x, r.z).length();
        let l = self.lip * (1.0 + (k * r).abs());
        let (lo, hi) = (vec3(-r, self.lo.y, -r), vec3(r, self.hi.y, r));
        Self::mk(Node::Twist(self, k), lo, hi, l)
    }
    /// Bends the X axis upward, in degrees per metre.
    pub fn bend(self, deg: f32) -> Self {
        let k = deg.to_radians();
        let r = self.lo.abs().max(self.hi.abs());
        let l = self.lip * (1.0 + (k * r.max_element()).abs());
        let e = Vec3::splat(r.length());
        Self::mk(Node::Bend(self, k), -e, e, l)
    }
    pub fn mirror(self, x: bool, y: bool, z: bool) -> Self {
        let m = BVec3::new(x, y, z);
        let e = self.lo.abs().max(self.hi.abs());
        let (lo, hi, l) = (Vec3::select(m, -e, self.lo), Vec3::select(m, e, self.hi), self.lip);
        Self::mk(Node::Mirror(self, m), lo, hi, l)
    }
    /// Copies on a grid; `count` is the number of copies per axis (centred).
    pub fn repeat(self, step: Vec3, count: UVec3) -> Self {
        let n = count.max(UVec3::ONE);
        let half = (n - UVec3::ONE).as_vec3() * 0.5 * step.abs();
        let (lo, hi, l) = (self.lo - half, self.hi + half, self.lip);
        Self::mk(Node::Repeat(self, step.abs().max(Vec3::splat(1e-6)), n.as_ivec3()), lo, hi, l)
    }
    pub fn radial(self, n: u32) -> Self {
        let r = self.lo.abs().max(self.hi.abs());
        let r = vec2(r.x, r.z).length();
        let (lo, hi, l) = (vec3(-r, self.lo.y, -r), vec3(r, self.hi.y, r), self.lip);
        Self::mk(Node::Radial(self, n.max(1)), lo, hi, l)
    }
    pub fn roughen(self, amp: f32, scale: f32, oct: u32, seed: u32, kind: NoiseKind) -> Self {
        let freq = 1.0 / scale.max(1e-5);
        let (lo, hi, l) = (self.lo - amp.abs(), self.hi + amp.abs(), self.lip + amp.abs() * freq * 2.5);
        Self::mk(Node::Noise { s: self, amp, freq, oct, seed, kind }, lo, hi, l)
    }
    pub fn warp(self, amp: f32, scale: f32, seed: u32) -> Self {
        let freq = 1.0 / scale.max(1e-5);
        let (lo, hi, l) = (self.lo - amp.abs(), self.hi + amp.abs(), self.lip * (1.0 + amp.abs() * freq * 2.0));
        Self::mk(Node::Warp { s: self, amp, freq, seed }, lo, hi, l)
    }
    pub fn paint(self, c: Vec4) -> Self {
        let (lo, hi, l) = (self.lo, self.hi, self.lip);
        Self::mk(Node::Paint(self, c), lo, hi, l)
    }
    pub fn material(self, m: &str) -> Self {
        let (lo, hi, l) = (self.lo, self.hi, self.lip);
        Self::mk(Node::Mat(self, m.into()), lo, hi, l)
    }
    pub fn bounds(&self) -> (Vec3, Vec3) {
        (self.lo, self.hi)
    }

    /// Signed distance estimate: negative inside.
    pub fn eval(&self, p: Vec3) -> f32 {
        match &*self.n {
            Node::Sphere(r) => p.length() - r,
            Node::Box(h, r) => {
                let q = p.abs() - (*h - *r);
                q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - r
            }
            Node::Cylinder(r, h, rd) => {
                let d = vec2(vec2(p.x, p.z).length() - r + rd, p.y.abs() - h + rd);
                d.max_element().min(0.0) + d.max(Vec2::ZERO).length() - rd
            }
            Node::Capsule(a, b, ra, rb) => round_cone(p, *a, *b, *ra, *rb),
            Node::Torus(r, t) => vec2(vec2(p.x, p.z).length() - r, p.y).length() - t,
            Node::Cone(r1, r2, h) => {
                let q = vec2(vec2(p.x, p.z).length(), p.y);
                let (k1, k2) = (vec2(*r2, *h), vec2(r2 - r1, 2.0 * h));
                let ca = vec2(q.x - q.x.min(if q.y < 0.0 { *r1 } else { *r2 }), q.y.abs() - h);
                let cb = q - k1 + k2 * ((k1 - q).dot(k2) / k2.length_squared()).clamp(0.0, 1.0);
                let s = if cb.x < 0.0 && ca.y < 0.0 { -1.0 } else { 1.0 };
                s * ca.length_squared().min(cb.length_squared()).sqrt()
            }
            Node::Ellipsoid(r) => {
                let (k0, k1) = ((p / *r).length(), (p / (*r * *r)).length());
                if k1 < 1e-9 { -r.min_element() } else { k0 * (k0 - 1.0) / k1 }
            }
            Node::Plane(n, d) => n.dot(p) - d,
            Node::Octahedron(s) => {
                let p = p.abs();
                let m = p.element_sum() - s;
                let q = if 3.0 * p.x < m { p } else if 3.0 * p.y < m { p.yzx() } else if 3.0 * p.z < m { p.zxy() } else { return m * 0.577_350_3 };
                let k = (0.5 * (q.z - q.y + s)).clamp(0.0, *s);
                vec3(q.x, q.y - s + k, q.z - k).length()
            }
            Node::Prism(n, r, h) => {
                let an = std::f32::consts::PI / *n as f32;
                let a = p.x.atan2(p.z);
                let a = (a + an).rem_euclid(2.0 * an) - an;
                let l = vec2(p.x, p.z).length();
                let q = vec2(l * a.cos(), l * a.sin().abs());
                let side = r * an.tan();
                let e = vec2(q.x - r, q.y - side);
                let flat = if e.y <= 0.0 { e.x } else { vec2(e.x, e.y).length() * if e.x > 0.0 || e.y > 0.0 { 1.0 } else { -1.0 } };
                let d = vec2(flat, p.y.abs() - h);
                d.max_element().min(0.0) + d.max(Vec2::ZERO).length()
            }
            Node::Gyroid(k, t) => {
                let q = p * *k;
                let g = q.x.sin() * q.y.cos() + q.y.sin() * q.z.cos() + q.z.sin() * q.x.cos();
                (g / (k * 1.5)).abs() - t * 0.5
            }
            Node::Extrude(poly, h) => {
                let d = vec2(polygon_dist(p.xy(), poly), p.z.abs() - h);
                d.max_element().min(0.0) + d.max(Vec2::ZERO).length()
            }
            Node::Revolve(poly) => polygon_dist(vec2(vec2(p.x, p.z).length(), p.y), poly),
            Node::Tube(pts) => pts.windows(2).map(|w| round_cone(p, w[0].0, w[1].0, w[0].1, w[1].1)).fold(f32::INFINITY, f32::min),
            Node::Mesh(b) => b.signed_distance(p),
            Node::Field(f) => f(p),
            Node::Union(list, k) => {
                let mut d = f32::INFINITY;
                for s in list {
                    if box_dist(p, s.lo, s.hi) > d.max(0.0) * s.lip + k {
                        continue;
                    }
                    d = if d.is_infinite() { s.eval(p) } else { smin(d, s.eval(p), *k).0 };
                }
                if d.is_infinite() { list.iter().map(|s| box_dist(p, s.lo, s.hi)).fold(1e9, f32::min) } else { d }
            }
            Node::Sub(a, b, k) => {
                let da = a.eval(p);
                if da > *k && box_dist(p, b.lo, b.hi) > 0.0 {
                    return da;
                }
                -smin(-da, b.eval(p), *k).0
            }
            Node::Inter(a, b, k) => -smin(-a.eval(p), -b.eval(p), *k).0,
            Node::Morph(a, b, t) => a.eval(p) * (1.0 - t) + b.eval(p) * t,
            Node::Xf(s, inv, k) => s.eval(inv.transform_point3(p)) * k,
            Node::Round(s, r) => s.eval(p) - r,
            Node::Shell(s, t) => s.eval(p).abs() - t,
            Node::Elongate(s, h) => s.eval(p - p.clamp(-*h, *h)),
            _ => {
                let (s, q) = self.domain(p).expect("domain node");
                let d = s.eval(q);
                match &*self.n {
                    Node::Noise { amp, freq, oct, seed, kind, .. } => {
                        if d.abs() > amp.abs() * 4.0 {
                            return d;
                        }
                        let q = p * *freq;
                        d - amp * match kind {
                            NoiseKind::Fbm => noise::fbm(q, *oct, 0.5, 2.0, *seed),
                            NoiseKind::Ridged => noise::ridged(q, *oct, 0.5, 2.0, *seed) * 2.0 - 1.0,
                            NoiseKind::Cells => noise::worley(q, *seed).0 * -2.0 + 1.0,
                        }
                    }
                    _ => d,
                }
            }
        }
    }

    /// For nodes that only change the lookup position or appearance: the child and mapped point.
    fn domain(&self, p: Vec3) -> Option<(&Sdf, Vec3)> {
        Some(match &*self.n {
            Node::Twist(s, k) => {
                let (sn, c) = (p.y * k).sin_cos();
                (s, vec3(c * p.x - sn * p.z, p.y, sn * p.x + c * p.z))
            }
            Node::Bend(s, k) => {
                let (sn, c) = (p.x * k).sin_cos();
                (s, vec3(c * p.x - sn * p.y, sn * p.x + c * p.y, p.z))
            }
            Node::Mirror(s, m) => (s, Vec3::select(*m, p.abs(), p)),
            Node::Repeat(s, step, n) => {
                let half = (*n - IVec3::ONE).as_vec3() * 0.5;
                let i = (p / *step + half).round().clamp(Vec3::ZERO, (*n - IVec3::ONE).as_vec3());
                (s, p - (i - half) * *step)
            }
            Node::Radial(s, n) => {
                let an = std::f32::consts::TAU / *n as f32;
                let a = p.x.atan2(p.z);
                let r = (a / an).round() * an;
                let (sn, c) = r.sin_cos();
                (s, vec3(c * p.x - sn * p.z, p.y, sn * p.x + c * p.z))
            }
            Node::Warp { s, amp, freq, seed } => (s, p + noise::curl(p * *freq, *seed) * *amp * 0.4),
            Node::Noise { s, .. } | Node::Paint(s, _) | Node::Mat(s, _) => (s, p),
            _ => return None,
        })
    }

    /// Colour and material at a surface point, blended the same way as the shape.
    fn look(&self, p: Vec3) -> (f32, Look) {
        let plain = Look { col: Vec4::ONE, mat: None };
        let mix = |a: (f32, Look), b: (f32, Look), k: f32| {
            let (d, t) = smin(a.0, b.0, k);
            (d, Look { col: a.1.col.lerp(b.1.col, t), mat: if t < 0.5 { a.1.mat } else { b.1.mat } })
        };
        match &*self.n {
            Node::Union(list, k) => {
                let mut acc: Option<(f32, Look)> = None;
                for s in list {
                    if let Some(a) = &acc
                        && box_dist(p, s.lo, s.hi) > a.0.max(0.0) * s.lip + k
                    {
                        continue;
                    }
                    let b = s.look(p);
                    acc = Some(match acc { None => b, Some(a) => mix(a, b, *k) });
                }
                acc.unwrap_or((1e9, plain))
            }
            Node::Sub(a, b, k) => {
                // The cut face takes the cutter's look only if the cutter has one.
                let (x, y) = (a.look(p), b.look(p));
                let (d, t) = smin(-x.0, y.0, *k);
                let own = y.1.mat.is_some() || y.1.col != Vec4::ONE;
                (-d, if own && t > 0.5 { y.1 } else { x.1 })
            }
            Node::Inter(a, b, k) => {
                let (x, y) = (a.look(p), b.look(p));
                let (d, t) = smin(-x.0, -y.0, *k);
                let own = y.1.mat.is_some() || y.1.col != Vec4::ONE;
                (-d, if own && t > 0.5 { y.1 } else { x.1 })
            }
            Node::Morph(a, b, t) => {
                let (x, y) = (a.look(p), b.look(p));
                (x.0 * (1.0 - t) + y.0 * t, Look { col: x.1.col.lerp(y.1.col, *t), mat: if *t < 0.5 { x.1.mat } else { y.1.mat } })
            }
            Node::Xf(s, inv, k) => { let (d, l) = s.look(inv.transform_point3(p)); (d * k, l) }
            Node::Round(s, _) | Node::Shell(s, _) => (self.eval(p), s.look(p).1),
            Node::Elongate(s, h) => s.look(p - p.clamp(-*h, *h)),
            Node::Paint(s, c) => { let (d, l) = s.look(p); (d, Look { col: *c, ..l }) }
            Node::Mat(s, m) => { let (d, l) = s.look(p); (d, Look { mat: Some(m.clone()), ..l }) }
            _ => match self.domain(p) {
                Some((s, q)) => (self.eval(p), s.look(q).1),
                None => (self.eval(p), plain),
            },
        }
    }

    pub fn gradient(&self, p: Vec3, e: f32) -> Vec3 {
        const K: [Vec3; 4] = [Vec3::new(1., -1., -1.), Vec3::new(-1., -1., 1.), Vec3::new(-1., 1., -1.), Vec3::new(1., 1., 1.)];
        K.iter().map(|k| *k * self.eval(p + *k * e)).sum::<Vec3>().normalize_or(Vec3::Y)
    }

    /// Meshes the surface. `voxel` is the cell size in metres. `sharp` in 0..1 controls how strongly
    /// edges are kept crisp. `keep` in 0..1 is the detail kept after flat areas are simplified (1 = all).
    pub fn mesh_surface(&self, voxel: f32, sharp: f32, smooth_angle: f32, simplify: bool) -> Result<Geo, String> {
        let size = self.hi - self.lo;
        if size.max_element() > 1e5 {
            return Err("this shape is unbounded (plane or gyroid): intersect it with a finite shape first".into());
        }
        if !(voxel > 0.0) {
            return Err("voxel size must be greater than zero".into());
        }
        let lo = self.lo - voxel * 1.5;
        let dims = ((size + voxel * 3.0) / voxel).ceil().as_uvec3() + UVec3::ONE;
        let total = dims.x as u64 * dims.y as u64 * dims.z as u64;
        if total > 400_000_000 {
            return Err(format!("{}x{}x{} cells is too fine: raise the voxel size above {:.4}", dims.x, dims.y, dims.z, voxel * (total as f32 / 4e8).cbrt()));
        }
        let (nx, ny, nz) = (dims.x as usize, dims.y as usize, dims.z as usize);
        let at = |x: usize, y: usize, z: usize| lo + uvec3(x as u32, y as u32, z as u32).as_vec3() * voxel;
        // Coarse pass: blocks whose centre is farther from the surface than the field could change
        // across them are filled without sampling.
        const B: usize = 8;
        let (bx, by, bz) = (nx.div_ceil(B), ny.div_ceil(B), nz.div_ceil(B));
        let reach = (B as f32 * 0.5 + 1.0) * voxel * 3f32.sqrt() * self.lip;
        let blocks: Vec<f32> = (0..bx * by * bz)
            .into_par_iter()
            .map(|i| {
                let c = uvec3((i % bx) as u32, (i / bx % by) as u32, (i / bx / by) as u32).as_vec3();
                let d = self.eval(lo + (c * B as f32 + B as f32 * 0.5 - 0.5) * voxel);
                if d.abs() > reach { d } else { f32::NAN }
            })
            .collect();
        let mut grid = vec![0f32; nx * ny * nz];
        grid.par_chunks_mut(nx * ny).enumerate().for_each(|(z, slice)| {
            for (y, row) in slice.chunks_mut(nx).enumerate() {
                for (xb, cells) in row.chunks_mut(B).enumerate() {
                    let b = blocks[xb + bx * (y / B + by * (z / B))];
                    if b.is_nan() {
                        for (i, c) in cells.iter_mut().enumerate() {
                            *c = self.eval(at(xb * B + i, y, z));
                        }
                    } else {
                        cells.fill(b);
                    }
                }
            }
        });
        let g = |x: usize, y: usize, z: usize| grid[x + nx * (y + ny * z)];
        // One vertex per surface cell.
        let lambda = 0.02 + (1.0 - sharp.clamp(0.0, 1.0)) * 4.0;
        let eps = voxel * 0.05;
        let layers: Vec<Vec<(u32, Vec3)>> = (0..nz - 1)
            .into_par_iter()
            .map(|z| {
                let mut out = Vec::new();
                for y in 0..ny - 1 {
                    for x in 0..nx - 1 {
                        let c: [f32; 8] = std::array::from_fn(|i| g(x + (i & 1), y + (i >> 1 & 1), z + (i >> 2 & 1)));
                        let neg = c.iter().filter(|v| **v < 0.0).count();
                        if neg == 0 || neg == 8 {
                            continue;
                        }
                        let base = at(x, y, z);
                        let corner = |i: usize| vec3((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2 & 1) as f32);
                        let (mut ata, mut atb, mut mass, mut n) = (Mat3::ZERO, Vec3::ZERO, Vec3::ZERO, 0.0);
                        let mut hits: [(Vec3, Vec3); 12] = [(Vec3::ZERO, Vec3::ZERO); 12];
                        for a in 0..8usize {
                            for bit in [1, 2, 4] {
                                let b = a | bit;
                                if b == a || (c[a] < 0.0) == (c[b] < 0.0) {
                                    continue;
                                }
                                // Linear guess, then one corrected step.
                                let (pa, pb) = (corner(a), corner(b));
                                let mut t = c[a] / (c[a] - c[b]);
                                let m = self.eval(base + pa.lerp(pb, t) * voxel);
                                if (m < 0.0) == (c[a] < 0.0) { t += (1.0 - t) * m / (m - c[b]) } else { t *= c[a] / (c[a] - m) }
                                let q = pa.lerp(pb, t.clamp(0.0, 1.0));
                                hits[n as usize] = (q, self.gradient(base + q * voxel, eps));
                                mass += q;
                                n += 1.0;
                            }
                        }
                        mass /= n;
                        for (q, nn) in &hits[..n as usize] {
                            ata += Mat3::from_cols(*nn * nn.x, *nn * nn.y, *nn * nn.z);
                            atb += *nn * nn.dot(*q - mass);
                        }
                        ata += Mat3::from_diagonal(Vec3::splat(lambda));
                        let q = (mass + ata.inverse() * atb).clamp(Vec3::splat(0.001), Vec3::splat(0.999));
                        out.push(((x + nx * y) as u32, base + q * voxel));
                    }
                }
                out
            })
            .collect();
        let mut ids: Vec<Vec<u32>> = Vec::with_capacity(nz);
        let mut geo = Geo::new();
        for l in &layers {
            let mut m = vec![u32::MAX; nx * ny];
            for (c, p) in l {
                m[*c as usize] = geo.pos.len() as u32;
                geo.pos.push(*p);
            }
            ids.push(m);
        }
        if geo.pos.is_empty() {
            return Err("the shape is empty: nothing is inside it at this voxel size".into());
        }
        // A quad for every grid edge that crosses the surface.
        for z in 1..nz - 1 {
            for y in 1..ny - 1 {
                for x in 1..nx - 1 {
                    let d = g(x, y, z) < 0.0;
                    for axis in 0..3 {
                        let o = match axis { 0 => g(x + 1, y, z), 1 => g(x, y + 1, z), _ => g(x, y, z + 1) } < 0.0;
                        if d == o {
                            continue;
                        }
                        let id = |dx: usize, dy: usize, dz: usize| ids[z - dz][x - dx + nx * (y - dy)];
                        let mut q = match axis {
                            0 => [id(0, 0, 0), id(0, 1, 0), id(0, 1, 1), id(0, 0, 1)],
                            1 => [id(0, 0, 0), id(0, 0, 1), id(1, 0, 1), id(1, 0, 0)],
                            _ => [id(0, 0, 0), id(1, 0, 0), id(1, 1, 0), id(0, 1, 0)],
                        };
                        if q.contains(&u32::MAX) {
                            continue;
                        }
                        if !d {
                            q.reverse();
                        }
                        let p = q.map(|i| geo.pos[i as usize]);
                        if p[0].distance_squared(p[2]) <= p[1].distance_squared(p[3]) { geo.idx.extend([q[0], q[1], q[2], q[0], q[2], q[3]]) } else { geo.idx.extend([q[1], q[2], q[3], q[1], q[3], q[0]]) }
                    }
                }
            }
        }
        let looks: Vec<Look> = geo.pos.par_iter().map(|p| self.look(*p).1).collect();
        geo.fill_attributes();
        geo.mats.clear();
        let slots: Vec<u16> = looks.iter().map(|l| geo.material_slot(l.mat.as_deref().unwrap_or(""))).collect();
        geo.col = looks.iter().map(|l| l.col).collect();
        for t in 0..geo.tri_count() {
            let s = [0, 1, 2].map(|k| slots[geo.idx[t * 3 + k] as usize]);
            geo.tri_mat[t] = if s[1] == s[2] { s[1] } else { s[0] };
        }
        geo.compact();
        geo.compute_normals(smooth_angle);
        if simplify {
            geo = geo.simplify(0.02, voxel * 0.06 / size.max_element().max(1e-6), false);
            geo.compute_normals(smooth_angle);
        }
        crate::uv::box_project(&mut geo, 1.0);
        Ok(geo)
    }
}
