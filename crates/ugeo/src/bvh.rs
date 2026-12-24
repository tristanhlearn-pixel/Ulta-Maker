use crate::Geo;
use glam::*;

/// Triangle bounding volume hierarchy for ray casts, closest-point queries and inside tests.
#[derive(Clone, Debug)]
pub struct Bvh {
    nodes: Vec<Node>,
    tris: Vec<[Vec3; 3]>,
    /// Original triangle index for each entry in `tris`.
    ids: Vec<u32>,
}

#[derive(Clone, Copy, Debug)]
struct Node {
    min: Vec3,
    max: Vec3,
    /// Leaf: first triangle. Inner: index of the left child (right is +1).
    first: u32,
    /// Triangle count; zero for inner nodes.
    count: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub t: f32,
    pub tri: u32,
    pub normal: Vec3,
}

const LEAF: usize = 4;

impl Bvh {
    pub fn new(g: &Geo) -> Self {
        let mut items: Vec<(u32, [Vec3; 3], Vec3)> = (0..g.tri_count())
            .map(|t| {
                let p = g.tri(t);
                (t as u32, p, (p[0] + p[1] + p[2]) / 3.0)
            })
            .collect();
        let mut nodes = vec![Node { min: Vec3::ZERO, max: Vec3::ZERO, first: 0, count: 0 }];
        if !items.is_empty() {
            let mut stack = vec![(0usize, 0usize, items.len())];
            while let Some((node, start, end)) = stack.pop() {
                let slice = &mut items[start..end];
                let (mut lo, mut hi, mut clo, mut chi) = (Vec3::INFINITY, Vec3::NEG_INFINITY, Vec3::INFINITY, Vec3::NEG_INFINITY);
                for (_, p, c) in slice.iter() {
                    for v in p {
                        lo = lo.min(*v);
                        hi = hi.max(*v);
                    }
                    clo = clo.min(*c);
                    chi = chi.max(*c);
                }
                let n = end - start;
                nodes[node] = Node { min: lo, max: hi, first: start as u32, count: n as u32 };
                if n <= LEAF {
                    continue;
                }
                let e = chi - clo;
                let axis = if e.x >= e.y && e.x >= e.z { 0 } else if e.y >= e.z { 1 } else { 2 };
                if e[axis] <= 0.0 {
                    continue;
                }
                // Binned surface-area heuristic.
                const BINS: usize = 12;
                let bin = |c: Vec3| (((c[axis] - clo[axis]) / e[axis] * BINS as f32) as usize).min(BINS - 1);
                let mut b = [(Vec3::INFINITY, Vec3::NEG_INFINITY, 0usize); BINS];
                for (_, p, c) in slice.iter() {
                    let k = bin(*c);
                    for v in p {
                        b[k].0 = b[k].0.min(*v);
                        b[k].1 = b[k].1.max(*v);
                    }
                    b[k].2 += 1;
                }
                let half = |lo: Vec3, hi: Vec3| {
                    let d = (hi - lo).max(Vec3::ZERO);
                    d.x * d.y + d.y * d.z + d.z * d.x
                };
                let mut best = (f32::INFINITY, 0);
                for split in 1..BINS {
                    let side = |r: std::ops::Range<usize>| {
                        let (mut l, mut h, mut c) = (Vec3::INFINITY, Vec3::NEG_INFINITY, 0);
                        for x in &b[r] {
                            if x.2 > 0 {
                                l = l.min(x.0);
                                h = h.max(x.1);
                                c += x.2;
                            }
                        }
                        if c == 0 { f32::INFINITY } else { half(l, h) * c as f32 }
                    };
                    let cost = side(0..split) + side(split..BINS);
                    if cost < best.0 {
                        best = (cost, split);
                    }
                }
                if !best.0.is_finite() {
                    continue;
                }
                let mut mid = 0;
                for i in 0..n {
                    if bin(slice[i].2) < best.1 {
                        slice.swap(i, mid);
                        mid += 1;
                    }
                }
                if mid == 0 || mid == n {
                    continue;
                }
                let left = nodes.len();
                let empty = nodes[node];
                nodes.push(empty);
                nodes.push(empty);
                nodes[node].first = left as u32;
                nodes[node].count = 0;
                stack.push((left, start, start + mid));
                stack.push((left + 1, start + mid, end));
            }
        }
        Bvh { nodes, tris: items.iter().map(|i| i.1).collect(), ids: items.iter().map(|i| i.0).collect() }
    }

    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    /// Every triangle with its number in the mesh.
    pub fn triangles(&self) -> impl Iterator<Item = ([Vec3; 3], u32)> + '_ {
        self.tris.iter().copied().zip(self.ids.iter().copied())
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        (self.nodes[0].min, self.nodes[0].max)
    }

    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<Hit> {
        if self.tris.is_empty() {
            return None;
        }
        let inv = d.recip();
        let mut best: Option<Hit> = None;
        let mut far = max;
        let mut stack = [0u32; 64];
        let mut sp = 1;
        while sp > 0 {
            sp -= 1;
            let n = &self.nodes[stack[sp] as usize];
            if ray_box(o, inv, n.min, n.max, far).is_none() {
                continue;
            }
            if n.count > 0 {
                for i in n.first as usize..(n.first + n.count) as usize {
                    if let Some(t) = ray_tri(o, d, &self.tris[i])
                        && t < far
                    {
                        far = t;
                        let [a, b, c] = self.tris[i];
                        best = Some(Hit { t, tri: self.ids[i], normal: (b - a).cross(c - a).normalize_or_zero() });
                    }
                }
            } else {
                let (l, r) = (n.first, n.first + 1);
                let tl = ray_box(o, inv, self.nodes[l as usize].min, self.nodes[l as usize].max, far);
                let tr = ray_box(o, inv, self.nodes[r as usize].min, self.nodes[r as usize].max, far);
                // Visit the nearer child first.
                let (first, second) = if tl.unwrap_or(f32::INFINITY) < tr.unwrap_or(f32::INFINITY) { (l, r) } else { (r, l) };
                if tl.is_some() && tr.is_some() {
                    stack[sp] = second;
                    sp += 1;
                    stack[sp] = first;
                    sp += 1;
                } else if tl.is_some() || tr.is_some() {
                    stack[sp] = if tl.is_some() { l } else { r };
                    sp += 1;
                }
            }
        }
        best
    }

    pub fn occluded(&self, o: Vec3, d: Vec3, max: f32) -> bool {
        self.raycast(o, d, max).is_some()
    }

    /// Closest point on the surface: `(point, squared distance, triangle)`.
    pub fn closest(&self, p: Vec3) -> (Vec3, f32, u32) {
        let mut best = (Vec3::ZERO, f32::INFINITY, 0);
        if self.tris.is_empty() {
            return best;
        }
        let box_d2 = |n: &Node| (n.min - p).max(p - n.max).max(Vec3::ZERO).length_squared();
        let mut stack = [(0u32, 0f32); 64];
        let mut sp = 1;
        while sp > 0 {
            sp -= 1;
            let (i, d) = stack[sp];
            if d >= best.1 {
                continue;
            }
            let n = &self.nodes[i as usize];
            if n.count > 0 {
                for i in n.first as usize..(n.first + n.count) as usize {
                    let q = closest_on_tri(p, &self.tris[i]);
                    let d2 = q.distance_squared(p);
                    if d2 < best.1 {
                        best = (q, d2, self.ids[i]);
                    }
                }
            } else {
                let (l, r) = (n.first, n.first + 1);
                let (dl, dr) = (box_d2(&self.nodes[l as usize]), box_d2(&self.nodes[r as usize]));
                let (near, far) = if dl < dr { ((l, dl), (r, dr)) } else { ((r, dr), (l, dl)) };
                stack[sp] = far;
                stack[sp + 1] = near;
                sp += 2;
            }
        }
        best
    }

    /// Generalised winding number via solid angles: about 1 inside a closed mesh, 0 outside.
    /// Exact but linear, so prefer [`Bvh::inside`] for bulk queries.
    pub fn winding(&self, p: Vec3) -> f32 {
        let mut w = 0.0f64;
        for t in &self.tris {
            let (a, b, c) = ((t[0] - p).as_dvec3(), (t[1] - p).as_dvec3(), (t[2] - p).as_dvec3());
            let (la, lb, lc) = (a.length(), b.length(), c.length());
            let num = a.dot(b.cross(c));
            let den = la * lb * lc + a.dot(b) * lc + b.dot(c) * la + c.dot(a) * lb;
            w += 2.0 * num.atan2(den);
        }
        (w / (4.0 * std::f64::consts::PI)) as f32
    }

    /// Majority vote of three ray parity tests; robust to the odd hole or grazing hit.
    pub fn inside(&self, p: Vec3) -> bool {
        const DIRS: [Vec3; 3] = [Vec3::new(0.577, 0.601, 0.553), Vec3::new(-0.813, 0.311, 0.492), Vec3::new(0.217, -0.927, 0.306)];
        let mut votes = 0;
        for d in DIRS {
            if let Some(h) = self.raycast(p, d, f32::INFINITY)
                && h.normal.dot(d) > 0.0
            {
                votes += 1;
            }
        }
        votes >= 2
    }

    pub fn signed_distance(&self, p: Vec3) -> f32 {
        let d = self.closest(p).1.sqrt();
        if self.inside(p) { -d } else { d }
    }
}

fn ray_box(o: Vec3, inv: Vec3, lo: Vec3, hi: Vec3, far: f32) -> Option<f32> {
    let (a, b) = ((lo - o) * inv, (hi - o) * inv);
    let t0 = a.min(b).max_element().max(0.0);
    let t1 = a.max(b).min_element().min(far);
    (t0 <= t1 * 1.000001).then_some(t0)
}

fn ray_tri(o: Vec3, d: Vec3, t: &[Vec3; 3]) -> Option<f32> {
    let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - t[0];
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv;
    (t > 1e-6).then_some(t)
}

pub fn closest_on_tri(p: Vec3, t: &[Vec3; 3]) -> Vec3 {
    let [a, b, c] = *t;
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let den = 1.0 / (va + vb + vc);
    a + ab * (vb * den) + ac * (vc * den)
}
