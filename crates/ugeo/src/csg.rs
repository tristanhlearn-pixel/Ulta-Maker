//! Exact booleans on closed meshes using BSP trees in double precision.
use crate::Geo;
use glam::*;

#[derive(Clone, Copy)]
struct Vtx {
    p: DVec3,
    n: Vec3,
    uv: Vec2,
    col: Vec4,
    mask: Vec2,
}

impl Vtx {
    fn lerp(&self, o: &Vtx, t: f64) -> Vtx {
        let s = t as f32;
        Vtx { p: self.p.lerp(o.p, t), n: self.n.lerp(o.n, s), uv: self.uv.lerp(o.uv, s), col: self.col.lerp(o.col, s), mask: self.mask.lerp(o.mask, s) }
    }
}

#[derive(Clone, Copy)]
struct Plane {
    n: DVec3,
    w: f64,
}

#[derive(Clone)]
struct Polygon {
    v: Vec<Vtx>,
    plane: Plane,
    mat: u16,
}

impl Polygon {
    fn flip(&mut self) {
        self.v.reverse();
        self.v.iter_mut().for_each(|v| v.n = -v.n);
        self.plane = Plane { n: -self.plane.n, w: -self.plane.w };
    }
}

impl Plane {
    fn split(&self, poly: Polygon, eps: f64, cf: &mut Vec<Polygon>, cb: &mut Vec<Polygon>, front: &mut Vec<Polygon>, back: &mut Vec<Polygon>) {
        let d: Vec<f64> = poly.v.iter().map(|v| self.n.dot(v.p) - self.w).collect();
        let (f, b) = (d.iter().any(|x| *x > eps), d.iter().any(|x| *x < -eps));
        match (f, b) {
            (false, false) => if self.n.dot(poly.plane.n) > 0.0 { cf.push(poly) } else { cb.push(poly) },
            (true, false) => front.push(poly),
            (false, true) => back.push(poly),
            (true, true) => {
                let (mut fv, mut bv) = (Vec::new(), Vec::new());
                let n = poly.v.len();
                for i in 0..n {
                    let j = (i + 1) % n;
                    let (vi, vj) = (poly.v[i], poly.v[j]);
                    if d[i] >= -eps {
                        fv.push(vi);
                    }
                    if d[i] <= eps {
                        bv.push(vi);
                    }
                    if (d[i] > eps && d[j] < -eps) || (d[i] < -eps && d[j] > eps) {
                        let v = vi.lerp(&vj, d[i] / (d[i] - d[j]));
                        fv.push(v);
                        bv.push(v);
                    }
                }
                if fv.len() >= 3 {
                    front.push(Polygon { v: fv, ..poly.clone() });
                }
                if bv.len() >= 3 {
                    back.push(Polygon { v: bv, ..poly });
                }
            }
        }
    }
}

/// Nodes live in an arena so deep trees cannot overflow the stack.
#[derive(Default)]
struct Bsp {
    nodes: Vec<BspNode>,
    eps: f64,
}

#[derive(Default)]
struct BspNode {
    plane: Option<Plane>,
    front: Option<usize>,
    back: Option<usize>,
    polys: Vec<Polygon>,
}

impl Bsp {
    fn new(polys: Vec<Polygon>, eps: f64) -> Self {
        let mut b = Bsp { nodes: vec![BspNode::default()], eps };
        b.build(polys);
        b
    }

    fn build(&mut self, polys: Vec<Polygon>) {
        let mut stack = vec![(0usize, polys)];
        while let Some((i, polys)) = stack.pop() {
            if polys.is_empty() {
                continue;
            }
            let plane = *self.nodes[i].plane.get_or_insert_with(|| {
                // Sample a few candidates and keep the one that splits least and balances best.
                let step = (polys.len() / 7).max(1);
                polys
                    .iter()
                    .step_by(step)
                    .map(|c| {
                        let (mut f, mut b, mut s) = (0i64, 0i64, 0i64);
                        for q in polys.iter().step_by((polys.len() / 64).max(1)) {
                            let (mut x, mut y) = (false, false);
                            for v in &q.v {
                                let d = c.plane.n.dot(v.p) - c.plane.w;
                                x |= d > 1e-6;
                                y |= d < -1e-6;
                            }
                            s += (x && y) as i64;
                            f += (x && !y) as i64;
                            b += (y && !x) as i64;
                        }
                        (s * 8 + (f - b).abs(), c.plane)
                    })
                    .min_by_key(|c| c.0)
                    .unwrap()
                    .1
            });
            let (mut same, mut opp, mut front, mut back) = (vec![], vec![], vec![], vec![]);
            for p in polys {
                plane.split(p, self.eps, &mut same, &mut opp, &mut front, &mut back);
            }
            self.nodes[i].polys.append(&mut same);
            self.nodes[i].polys.append(&mut opp);
            if !front.is_empty() {
                let c = self.nodes[i].front.unwrap_or_else(|| { self.nodes.push(BspNode::default()); self.nodes.len() - 1 });
                self.nodes[i].front = Some(c);
                stack.push((c, front));
            }
            if !back.is_empty() {
                let c = self.nodes[i].back.unwrap_or_else(|| { self.nodes.push(BspNode::default()); self.nodes.len() - 1 });
                self.nodes[i].back = Some(c);
                stack.push((c, back));
            }
        }
    }

    fn invert(&mut self) {
        for n in &mut self.nodes {
            n.polys.iter_mut().for_each(Polygon::flip);
            if let Some(p) = &mut n.plane {
                *p = Plane { n: -p.n, w: -p.w };
            }
            std::mem::swap(&mut n.front, &mut n.back);
        }
    }

    /// Removes the parts of `polys` inside this solid.
    fn clip(&self, polys: Vec<Polygon>) -> Vec<Polygon> {
        let mut out = Vec::new();
        let mut stack = vec![(0usize, polys)];
        while let Some((i, polys)) = stack.pop() {
            let n = &self.nodes[i];
            let Some(plane) = n.plane else {
                out.extend(polys);
                continue;
            };
            let (mut f, mut b, mut f2, mut b2) = (vec![], vec![], vec![], vec![]);
            for p in polys {
                plane.split(p, self.eps, &mut f, &mut b, &mut f2, &mut b2);
            }
            f.append(&mut f2);
            b.append(&mut b2);
            match n.front {
                Some(c) => stack.push((c, f)),
                None => out.append(&mut f),
            }
            if let Some(c) = n.back {
                stack.push((c, b));
            }
        }
        out
    }

    fn clip_to(&mut self, o: &Bsp) {
        for n in &mut self.nodes {
            n.polys = o.clip(std::mem::take(&mut n.polys));
        }
    }

    fn all(self) -> Vec<Polygon> {
        self.nodes.into_iter().flat_map(|n| n.polys).collect()
    }
}

fn polygons(g: &Geo, mats: &[u16]) -> Vec<Polygon> {
    (0..g.tri_count())
        .filter_map(|t| {
            let v: Vec<Vtx> = (0..3).map(|k| { let i = g.idx[t * 3 + k] as usize; Vtx { p: g.pos[i].as_dvec3(), n: g.nrm[i], uv: g.uv[i], col: g.col[i], mask: g.mask[i] } }).collect();
            let n = (v[1].p - v[0].p).cross(v[2].p - v[0].p);
            let l = n.length();
            (l > 1e-14).then(|| { let n = n / l; Polygon { plane: Plane { n, w: n.dot(v[0].p) }, v, mat: mats[g.tri_mat[t] as usize] } })
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Union,
    Subtract,
    Intersect,
}

/// Combines two closed meshes. Cut surfaces keep the material of the mesh they came from.
pub fn boolean(a: &Geo, b: &Geo, op: Op) -> Geo {
    let ((alo, ahi), (blo, bhi)) = (a.bounds(), b.bounds());
    let apart = a.is_empty() || b.is_empty() || alo.cmpgt(bhi).any() || blo.cmpgt(ahi).any();
    if apart {
        return match op {
            Op::Union => { let mut g = a.clone(); g.merge(b); g }
            Op::Subtract => a.clone(),
            Op::Intersect => Geo { mats: vec![String::new()], ..Default::default() },
        };
    }
    let eps = ((ahi - alo).length().max((bhi - blo).length()) as f64 * 2e-7).max(1e-7);
    let mut out = Geo { mats: a.mats.clone(), ..Default::default() };
    let am: Vec<u16> = (0..a.mats.len() as u16).collect();
    let bm: Vec<u16> = b.mats.iter().map(|m| out.material_slot(m)).collect();
    // Only triangles near the other mesh can be cut; the rest pass through untouched when they are
    // clearly outside the other solid's bounds.
    let (mut pa, pb) = (polygons(a, &am), polygons(b, &bm));
    let margin = (bhi - blo).as_dvec3() * 1e-3 + DVec3::splat(eps * 10.0);
    let (lo, hi) = (blo.as_dvec3() - margin, bhi.as_dvec3() + margin);
    let mut untouched = Vec::new();
    if op != Op::Intersect {
        pa.retain(|p| {
            let (l, h) = p.v.iter().fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(a, b), v| (a.min(v.p), b.max(v.p)));
            let out_of_reach = l.cmpgt(hi).any() || h.cmplt(lo).any();
            if out_of_reach {
                untouched.push(p.clone());
            }
            !out_of_reach
        });
    }
    // Classification of B against A still needs all of A.
    let full_a = Bsp::new(polygons(a, &am), eps);
    let mut ta = Bsp::new(pa, eps);
    let mut tb = Bsp::new(pb, eps);
    let polys = match op {
        Op::Union => {
            ta.clip_to(&tb);
            tb.clip_to(&full_a);
            // Drop coplanar duplicates from B.
            tb.invert();
            tb.clip_to(&full_a);
            tb.invert();
            [ta.all(), tb.all()].concat()
        }
        Op::Subtract => {
            // A outside B, plus B's surface inside A, turned inward.
            // Working on the complement of A makes faces flush with B's vanish instead of doubling up.
            let mut inv_a = full_a;
            inv_a.invert();
            ta.invert();
            ta.clip_to(&tb);
            ta.invert();
            tb.clip_to(&inv_a);
            tb.invert();
            tb.clip_to(&inv_a);
            [ta.all(), tb.all()].concat()
        }
        Op::Intersect => {
            let mut inv_a = full_a;
            inv_a.invert();
            let mut inv_b = Bsp::new(polygons(b, &bm), eps);
            inv_b.invert();
            ta.invert();
            ta.clip_to(&inv_b);
            ta.invert();
            tb.clip_to(&inv_a);
            tb.invert();
            tb.clip_to(&inv_a);
            tb.invert();
            [ta.all(), tb.all()].concat()
        }
    };
    let smooth = 35.0;
    for p in polys.into_iter().chain(untouched) {
        let base = out.pos.len() as u32;
        for v in &p.v {
            let i = out.push_vertex(v.p.as_vec3(), v.n.normalize_or_zero(), v.uv) as usize;
            out.col[i] = v.col;
            out.mask[i] = v.mask;
        }
        for k in 1..p.v.len() as u32 - 1 {
            out.idx.extend([base, base + k, base + k + 1]);
            out.tri_mat.push(p.mat);
        }
    }
    out.fill_attributes();
    fix_t_junctions(&mut out, eps as f32 * 20.0);
    out.compact();
    out.compute_normals(smooth);
    out
}

/// BSP splitting leaves vertices sitting on neighbours' edges, which show as cracks and break
/// simplification. This splits those edges so the mesh is watertight again.
fn fix_t_junctions(g: &mut Geo, eps: f32) {
    use std::collections::HashMap;
    let mut weld = g.weld_map(eps);
    for i in 0..g.pos.len() {
        g.pos[i] = g.pos[weld[i] as usize];
    }
    let (lo, hi) = g.bounds();
    let uniq: Vec<u32> = (0..g.pos.len() as u32).filter(|i| weld[*i as usize] == *i).collect();
    let cell = ((hi - lo).max_element() / (uniq.len() as f32).cbrt().max(1.0)).max(eps * 4.0);
    let id = |p: Vec3| ((p - lo) / cell).floor().as_ivec3();
    let mut cells: HashMap<IVec3, Vec<u32>> = HashMap::new();
    for i in uniq {
        cells.entry(id(g.pos[i as usize])).or_default().push(i);
    }
    // Only edges without a partner can hide a junction.
    let mut count: HashMap<(u32, u32), i32> = HashMap::new();
    for t in g.idx.chunks_exact(3) {
        for k in 0..3 {
            *count.entry((weld[t[k] as usize], weld[t[(k + 1) % 3] as usize])).or_default() += 1;
        }
    }
    let mut queue: Vec<([u32; 3], u16)> = g.idx.chunks_exact(3).zip(&g.tri_mat).map(|(t, m)| ([t[0], t[1], t[2]], *m)).collect();
    g.idx.clear();
    g.tri_mat.clear();
    let mut budget = queue.len() * 40 + 1000;
    'next: while let Some((t, m)) = queue.pop() {
        budget = budget.saturating_sub(1);
        if budget > 0 {
            for k in 0..3 {
                let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                let (wa, wb, wc) = (weld[a as usize], weld[b as usize], weld[c as usize]);
                if wa == wb || count.contains_key(&(wb, wa)) && count.contains_key(&(wa, wb)) {
                    continue;
                }
                let (pa, pb) = (g.pos[a as usize], g.pos[b as usize]);
                let d = pb - pa;
                let l2 = d.length_squared();
                if l2 < eps * eps {
                    continue;
                }
                let (i0, i1) = (id(pa.min(pb) - eps), id(pa.max(pb) + eps));
                let mut best: Option<(f32, u32)> = None;
                for x in i0.x..=i1.x {
                    for y in i0.y..=i1.y {
                        for z in i0.z..=i1.z {
                            let Some(list) = cells.get(&ivec3(x, y, z)) else { continue };
                            for &v in list {
                                if v == wa || v == wb || v == wc {
                                    continue;
                                }
                                let p = g.pos[v as usize];
                                let s = (p - pa).dot(d) / l2;
                                if s > 1e-4 && s < 1.0 - 1e-4 && p.distance_squared(pa + d * s) < eps * eps && best.is_none_or(|b| (s - 0.5).abs() < (b.0 - 0.5).abs()) {
                                    best = Some((s, v));
                                }
                            }
                        }
                    }
                }
                if let Some((s, v)) = best {
                    let n = g.lerp_vertex(a as usize, b as usize, s);
                    g.pos[n as usize] = g.pos[v as usize];
                    weld.push(v);
                    queue.push(([a, n, c], m));
                    queue.push(([n, b, c], m));
                    continue 'next;
                }
            }
        }
        g.idx.extend(t);
        g.tri_mat.push(m);
    }
}
