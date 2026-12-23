//! Polygon modelling on n-gon meshes with a face selection, in the style of a box-modelling tool:
//! select faces, extrude, inset, bevel, cut, subdivide.
use crate::{Geo, prims};
use glam::*;
use std::collections::{HashMap, HashSet};

type Edge = (u32, u32);
fn key(a: u32, b: u32) -> Edge {
    (a.min(b), a.max(b))
}

#[derive(Clone, Debug)]
pub struct Face {
    pub v: Vec<u32>,
    pub mat: u16,
    /// Free-form group name, for selecting the same faces again later.
    pub tag: u16,
}

#[derive(Clone, Debug, Default)]
pub struct Poly {
    pub pos: Vec<Vec3>,
    pub faces: Vec<Face>,
    pub sel: Vec<bool>,
    pub mats: Vec<String>,
    pub tags: Vec<String>,
    pub crease: HashMap<Edge, f32>,
}

impl Poly {
    pub fn from_faces(pos: Vec<Vec3>, faces: Vec<Vec<u32>>) -> Result<Self, String> {
        for (i, f) in faces.iter().enumerate() {
            if f.len() < 3 {
                return Err(format!("face {} has fewer than three vertices", i + 1));
            }
            if let Some(v) = f.iter().find(|v| **v as usize >= pos.len()) {
                return Err(format!("face {} uses vertex {} but there are only {}", i + 1, v + 1, pos.len()));
            }
        }
        let n = faces.len();
        Ok(Poly { pos, faces: faces.into_iter().map(|v| Face { v, mat: 0, tag: 0 }).collect(), sel: vec![true; n], mats: vec![String::new()], tags: vec![String::new()], crease: HashMap::new() })
    }

    pub fn cuboid(size: Vec3, segs: UVec3) -> Self {
        let s = segs.max(UVec3::ONE);
        let mut ids: HashMap<UVec3, u32> = HashMap::new();
        let mut pos = Vec::new();
        let mut faces = Vec::new();
        let mut v = |c: UVec3| {
            *ids.entry(c).or_insert_with(|| {
                pos.push((c.as_vec3() / s.as_vec3() - 0.5) * size);
                pos.len() as u32 - 1
            })
        };
        // (normal axis, u axis, v axis) with u × v = +normal.
        for (n, a, b) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
            for side in [0, s[n]] {
                for i in 0..s[a] {
                    for j in 0..s[b] {
                        let mut at = |di: u32, dj: u32| {
                            let mut c = UVec3::ZERO;
                            c[n] = side;
                            c[a] = i + di;
                            c[b] = j + dj;
                            v(c)
                        };
                        let mut q = vec![at(0, 0), at(1, 0), at(1, 1), at(0, 1)];
                        if side == 0 {
                            q.reverse();
                        }
                        faces.push(q);
                    }
                }
            }
        }
        Self::from_faces(pos, faces).unwrap()
    }

    pub fn grid(w: f32, d: f32, sx: u32, sz: u32) -> Self {
        let (sx, sz) = (sx.max(1), sz.max(1));
        let mut pos = Vec::new();
        for j in 0..=sz {
            for i in 0..=sx {
                pos.push(vec3((i as f32 / sx as f32 - 0.5) * w, 0.0, (j as f32 / sz as f32 - 0.5) * d));
            }
        }
        let r = sx + 1;
        let faces = (0..sz).flat_map(|j| (0..sx).map(move |i| { let a = j * r + i; vec![a, a + r, a + r + 1, a + 1] })).collect();
        Self::from_faces(pos, faces).unwrap()
    }

    /// Prism with n-gon caps; `r_top` may differ from `r_bottom` for tapers.
    pub fn cylinder(r_bottom: f32, r_top: f32, h: f32, sides: u32, hsegs: u32) -> Self {
        let (n, k) = (sides.max(3), hsegs.max(1));
        let mut pos = Vec::new();
        for j in 0..=k {
            let t = j as f32 / k as f32;
            let r = r_bottom + (r_top - r_bottom) * t;
            for i in 0..n {
                let (s, c) = (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
                pos.push(vec3(r * s, (t - 0.5) * h, r * c));
            }
        }
        let mut faces: Vec<Vec<u32>> = vec![(0..n).rev().collect(), (0..n).map(|i| k * n + i).collect()];
        for j in 0..k {
            for i in 0..n {
                let (a, b) = (j * n + i, j * n + (i + 1) % n);
                faces.push(vec![a, b, b + n, a + n]);
            }
        }
        Self::from_faces(pos, faces).unwrap()
    }

    pub fn from_geo(g: &Geo) -> Self {
        let weld = g.weld_map(g.default_eps());
        let mut p = Poly { pos: g.pos.clone(), mats: g.mats.clone(), tags: vec![String::new()], ..Default::default() };
        for (t, tri) in g.idx.chunks_exact(3).enumerate() {
            let v = [weld[tri[0] as usize], weld[tri[1] as usize], weld[tri[2] as usize]];
            if v[0] != v[1] && v[1] != v[2] && v[0] != v[2] {
                p.faces.push(Face { v: v.to_vec(), mat: g.tri_mat[t], tag: 0 });
            }
        }
        p.sel = vec![true; p.faces.len()];
        p.merge_coplanar();
        p.compact();
        p
    }

    /// Joins triangle pairs that form flat quads.
    fn merge_coplanar(&mut self) {
        let he = self.half_edges();
        let normals: Vec<Vec3> = (0..self.faces.len()).map(|f| self.normal(f)).collect();
        let mut used = vec![false; self.faces.len()];
        let mut out = Vec::new();
        for f in 0..self.faces.len() {
            if used[f] {
                continue;
            }
            used[f] = true;
            let v = self.faces[f].v.clone();
            let mut best: Option<(f32, usize, Vec<u32>)> = None;
            if v.len() == 3 {
                for k in 0..3 {
                    let (a, b, c) = (v[k], v[(k + 1) % 3], v[(k + 2) % 3]);
                    let Some(&g) = he.get(&(b, a)) else { continue };
                    if used[g] || self.faces[g].v.len() != 3 || self.faces[g].mat != self.faces[f].mat || normals[f].dot(normals[g]) < 0.99999 {
                        continue;
                    }
                    let d = *self.faces[g].v.iter().find(|x| **x != a && **x != b).unwrap();
                    let q = [a, d, b, c];
                    let p = q.map(|i| self.pos[i as usize]);
                    // Prefer the most rectangular pairing and reject concave ones.
                    let mut worst = 0.0f32;
                    let mut convex = true;
                    for i in 0..4 {
                        let (e0, e1) = ((p[(i + 3) % 4] - p[i]).normalize_or_zero(), (p[(i + 1) % 4] - p[i]).normalize_or_zero());
                        worst = worst.max(e0.dot(e1).abs());
                        convex &= e1.cross(e0).dot(normals[f]) > 1e-3;
                    }
                    if convex && best.as_ref().is_none_or(|b| worst < b.0) {
                        best = Some((worst, g, q.to_vec()));
                    }
                }
            }
            let mut face = self.faces[f].clone();
            if let Some((_, g, q)) = best {
                used[g] = true;
                face.v = q;
            }
            out.push(face);
        }
        self.sel = vec![true; out.len()];
        self.faces = out;
    }

    fn compact(&mut self) {
        let mut map = vec![u32::MAX; self.pos.len()];
        let mut pos = Vec::new();
        for f in &mut self.faces {
            for v in &mut f.v {
                if map[*v as usize] == u32::MAX {
                    map[*v as usize] = pos.len() as u32;
                    pos.push(self.pos[*v as usize]);
                }
                *v = map[*v as usize];
            }
        }
        self.crease = self.crease.iter().filter_map(|((a, b), w)| { let (a, b) = (map[*a as usize], map[*b as usize]); (a != u32::MAX && b != u32::MAX).then(|| (key(a, b), *w)) }).collect();
        self.pos = pos;
    }

    /// Directed edge → face on its left.
    fn half_edges(&self) -> HashMap<Edge, usize> {
        let mut m = HashMap::with_capacity(self.faces.len() * 4);
        for (i, f) in self.faces.iter().enumerate() {
            for k in 0..f.v.len() {
                m.insert((f.v[k], f.v[(k + 1) % f.v.len()]), i);
            }
        }
        m
    }

    /// Newell normal, valid for non-planar and concave faces.
    pub fn normal(&self, f: usize) -> Vec3 {
        self.area_vector(f).normalize_or(Vec3::Y)
    }

    fn area_vector(&self, f: usize) -> Vec3 {
        let v = &self.faces[f].v;
        let o = self.pos[v[0] as usize];
        (0..v.len()).map(|i| (self.pos[v[i] as usize] - o).cross(self.pos[v[(i + 1) % v.len()] as usize] - o)).sum::<Vec3>() * 0.5
    }

    pub fn area(&self, f: usize) -> f32 {
        self.area_vector(f).length()
    }

    pub fn center(&self, f: usize) -> Vec3 {
        let v = &self.faces[f].v;
        v.iter().map(|i| self.pos[*i as usize]).sum::<Vec3>() / v.len() as f32
    }

    pub fn selected(&self) -> Vec<usize> {
        (0..self.faces.len()).filter(|f| self.sel[*f]).collect()
    }

    fn sel_verts(&self) -> Vec<u32> {
        let mut s: Vec<u32> = self.selected().into_iter().flat_map(|f| self.faces[f].v.clone()).collect();
        s.sort_unstable();
        s.dedup();
        s
    }

    /// Extends the selection to neighbouring faces.
    pub fn grow(&mut self, steps: u32) {
        for _ in 0..steps {
            let v: HashSet<u32> = self.sel_verts().into_iter().collect();
            for (i, f) in self.faces.iter().enumerate() {
                self.sel[i] |= f.v.iter().any(|x| v.contains(x));
            }
        }
    }

    pub fn transform_sel(&mut self, m: Affine3A, pivot: Option<Vec3>) {
        let v = self.sel_verts();
        if v.is_empty() {
            return;
        }
        let c = pivot.unwrap_or_else(|| v.iter().map(|i| self.pos[*i as usize]).sum::<Vec3>() / v.len() as f32);
        for i in v {
            self.pos[i as usize] = m.transform_point3(self.pos[i as usize] - c) + c;
        }
    }

    pub fn delete_sel(&mut self) {
        let sel = std::mem::take(&mut self.sel);
        let mut it = sel.iter();
        self.faces.retain(|_| !*it.next().unwrap());
        self.sel = vec![false; self.faces.len()];
        self.compact();
    }

    fn push_face(&mut self, v: Vec<u32>, mat: u16, tag: u16, sel: bool) {
        self.faces.push(Face { v, mat, tag });
        self.sel.push(sel);
    }

    /// Extrudes the selection. As a region, shared edges stay joined; `individual` treats each face
    /// alone. `scale` resizes the moved faces about their centre. The moved faces stay selected.
    pub fn extrude(&mut self, dist: f32, individual: bool, dir: Option<Vec3>, scale: f32, steps: u32) {
        let steps = steps.max(1);
        for s in 0..steps {
            let k = scale.powf(1.0 / steps as f32);
            self.extrude_once(dist / steps as f32, individual, dir, k);
            let _ = s;
        }
    }

    fn extrude_once(&mut self, dist: f32, individual: bool, dir: Option<Vec3>, scale: f32) {
        let sel = self.selected();
        if individual {
            for f in sel {
                let (n, c) = (dir.unwrap_or(self.normal(f)), self.center(f));
                let old = self.faces[f].v.clone();
                let new: Vec<u32> = old.iter().map(|i| self.add(c + (self.pos[*i as usize] - c) * scale + n * dist)).collect();
                let (mat, tag) = (self.faces[f].mat, self.faces[f].tag);
                for k in 0..old.len() {
                    let j = (k + 1) % old.len();
                    self.push_face(vec![old[k], old[j], new[j], new[k]], mat, tag, false);
                }
                self.faces[f].v = new;
            }
            self.compact();
            return;
        }
        let he = self.half_edges();
        // Offset along the vertex normal of the region, lengthened so faces move the full distance.
        let mut acc: HashMap<u32, Vec<Vec3>> = HashMap::new();
        for &f in &sel {
            let n = self.normal(f);
            for v in &self.faces[f].v {
                acc.entry(*v).or_default().push(n);
            }
        }
        let verts = self.sel_verts();
        if verts.is_empty() {
            return;
        }
        let c = verts.iter().map(|i| self.pos[*i as usize]).sum::<Vec3>() / verts.len() as f32;
        let mut map = HashMap::new();
        for v in verts {
            let off = match dir {
                Some(d) => d * dist,
                None => {
                    let ns = &acc[&v];
                    let n = ns.iter().sum::<Vec3>().normalize_or(Vec3::Y);
                    let k = ns.iter().map(|m| m.dot(n)).fold(1.0f32, f32::min).max(0.3);
                    n * dist / k
                }
            };
            let p = self.pos[v as usize];
            let id = self.add(c + (p - c) * scale + off);
            map.insert(v, id);
        }
        for f in sel {
            let old = self.faces[f].v.clone();
            let (mat, tag) = (self.faces[f].mat, self.faces[f].tag);
            for k in 0..old.len() {
                let (a, b) = (old[k], old[(k + 1) % old.len()]);
                let inner = he.get(&(b, a)).is_some_and(|g| self.sel.get(*g).copied().unwrap_or(false));
                if !inner {
                    self.push_face(vec![a, b, map[&b], map[&a]], mat, tag, false);
                }
            }
            self.faces[f].v = old.iter().map(|v| map[v]).collect();
        }
        self.compact();
    }

    fn add(&mut self, p: Vec3) -> u32 {
        self.pos.push(p);
        self.pos.len() as u32 - 1
    }

    /// Shrinks the selection inward within its own surface, leaving a border of new faces.
    /// `depth` additionally moves the inner faces along their normal.
    pub fn inset(&mut self, amount: f32, depth: f32, individual: bool) {
        let sel = self.selected();
        let he = self.half_edges();
        // Outward-facing boundary edges of the region at each vertex, as inward directions.
        let mut inward: HashMap<(u32, usize), Vec<Vec3>> = HashMap::new();
        let mut normal: HashMap<(u32, usize), Vec3> = HashMap::new();
        let group = |f: usize| if individual { f } else { usize::MAX };
        let mut border: Vec<(usize, u32, u32)> = Vec::new();
        for &f in &sel {
            let n = self.normal(f);
            let v = &self.faces[f].v;
            for k in 0..v.len() {
                let (a, b) = (v[k], v[(k + 1) % v.len()]);
                *normal.entry((a, group(f))).or_default() += n;
                let outer = individual || !he.get(&(b, a)).is_some_and(|g| self.sel[*g]);
                if outer {
                    let d = n.cross(self.pos[b as usize] - self.pos[a as usize]).normalize_or_zero();
                    inward.entry((a, group(f))).or_default().push(d);
                    inward.entry((b, group(f))).or_default().push(d);
                    border.push((f, a, b));
                }
            }
        }
        let mut keys: Vec<(u32, usize)> = normal.keys().copied().collect();
        keys.sort_unstable();
        let mut map = HashMap::new();
        for k in keys {
            let mut p = self.pos[k.0 as usize];
            if let Some(d) = inward.get(&k) {
                let m = d.iter().sum::<Vec3>().normalize_or_zero();
                p += m * amount / d.iter().map(|x| x.dot(m)).fold(1.0f32, f32::min).max(0.2);
            } else if depth == 0.0 {
                map.insert(k, k.0);
                continue;
            }
            p += normal[&k].normalize_or_zero() * depth;
            let id = self.add(p);
            map.insert(k, id);
        }
        for (f, a, b) in border {
            let (mat, tag) = (self.faces[f].mat, self.faces[f].tag);
            self.push_face(vec![a, b, map[&(b, group(f))], map[&(a, group(f))]], mat, tag, false);
        }
        for f in sel {
            let g = group(f);
            self.faces[f].v.iter_mut().for_each(|v| *v = map[&(*v, g)]);
        }
        self.compact();
    }

    /// Edges where adjacent faces meet at more than `angle` degrees.
    pub fn sharp_edges(&self, angle: f32) -> HashSet<Edge> {
        let he = self.half_edges();
        let limit = angle.to_radians().cos();
        let n: Vec<Vec3> = (0..self.faces.len()).map(|f| self.normal(f)).collect();
        he.iter().filter(|((a, b), f)| a < b && he.get(&(*b, *a)).is_some_and(|g| n[**f].dot(n[*g]) < limit)).map(|((a, b), _)| key(*a, *b)).collect()
    }

    /// Border edges of the selected faces.
    pub fn sel_border(&self) -> HashSet<Edge> {
        let he = self.half_edges();
        he.iter().filter(|((a, b), f)| self.sel[**f] && !he.get(&(*b, *a)).is_some_and(|g| self.sel[*g])).map(|((a, b), _)| key(*a, *b)).collect()
    }

    pub fn set_crease(&mut self, edges: &HashSet<Edge>, weight: f32) {
        for e in edges {
            self.crease.insert(*e, weight);
        }
    }

    /// Rounds the given edges with `segs` steps. Corners where several bevelled edges meet become
    /// spherical patches.
    pub fn bevel(&mut self, edges: &HashSet<Edge>, width: f32, segs: u32) {
        let segs = segs.max(1) as usize;
        let he = self.half_edges();
        let edges: HashSet<Edge> = edges.iter().copied().filter(|(a, b)| he.contains_key(&(*a, *b)) && he.contains_key(&(*b, *a))).collect();
        if edges.is_empty() || width <= 0.0 {
            return;
        }
        let normals: Vec<Vec3> = (0..self.faces.len()).map(|f| self.normal(f)).collect();
        let on = |a: u32, b: u32| edges.contains(&key(a, b));
        let old = self.pos.clone();
        let p = |i: u32| old[i as usize];
        // Never eat more than just under half of the shortest edge at a vertex.
        let mut room = vec![f32::INFINITY; old.len()];
        for f in &self.faces {
            for k in 0..f.v.len() {
                let (a, b) = (f.v[k], f.v[(k + 1) % f.v.len()]);
                let l = p(a).distance(p(b)) * 0.49;
                room[a as usize] = room[a as usize].min(l);
                room[b as usize] = room[b as usize].min(l);
            }
        }
        let touched: HashSet<u32> = edges.iter().flat_map(|e| [e.0, e.1]).collect();
        // How far a corner slides along an unbevelled edge.
        let mut slide: HashMap<(u32, u32), f32> = HashMap::new();
        for f in &self.faces {
            let n = f.v.len();
            for k in 0..n {
                let (a, v, b) = (f.v[(k + n - 1) % n], f.v[k], f.v[(k + 1) % n]);
                let (da, db) = ((p(a) - p(v)).normalize_or_zero(), (p(b) - p(v)).normalize_or_zero());
                let sin = da.cross(db).length().max(0.2);
                for (bev, other) in [(a, b), (b, a)] {
                    if on(v, bev) && !on(v, other) {
                        let d = (width / sin).min(room[v as usize]);
                        let e = slide.entry((v, other)).or_insert(d);
                        *e = e.max(d);
                    }
                }
            }
        }
        let mut slid: HashMap<(u32, u32), u32> = HashMap::new();
        let mut keys: Vec<_> = slide.keys().copied().collect();
        keys.sort_unstable();
        for (v, o) in keys {
            let d = slide[&(v, o)];
            let id = self.add(p(v) + (p(o) - p(v)).normalize_or_zero() * d);
            slid.insert((v, o), id);
        }
        // New corner points per (face, vertex): one, or two where the face only touches the bevel.
        let mut corner: HashMap<(usize, u32), Vec<u32>> = HashMap::new();
        for fi in 0..self.faces.len() {
            let f = self.faces[fi].v.clone();
            let n = f.len();
            for k in 0..n {
                let (a, v, b) = (f[(k + n - 1) % n], f[k], f[(k + 1) % n]);
                if !touched.contains(&v) {
                    corner.insert((fi, v), vec![v]);
                    continue;
                }
                let pts = match (on(a, v), on(v, b)) {
                    (true, true) => {
                        let (da, db) = ((p(a) - p(v)).normalize_or_zero(), (p(b) - p(v)).normalize_or_zero());
                        let (na, nb) = (da.cross(normals[fi]).normalize_or_zero(), normals[fi].cross(db).normalize_or_zero());
                        let m = (na + nb).normalize_or((da + db).normalize_or_zero());
                        let w = (width / m.dot(na).max(0.25)).min(room[v as usize] * 1.4);
                        vec![self.add(p(v) + m * w)]
                    }
                    (true, false) => vec![slid[&(v, b)]],
                    (false, true) => vec![slid[&(v, a)]],
                    (false, false) => {
                        let mut l = vec![slid.get(&(v, a)).copied().unwrap_or(v), slid.get(&(v, b)).copied().unwrap_or(v)];
                        l.dedup();
                        l
                    }
                };
                corner.insert((fi, v), pts);
            }
        }
        // Arc of points across each bevelled edge end, from the left face's corner to the right's.
        let mut arcs: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
        let mut sorted: Vec<Edge> = edges.iter().copied().collect();
        sorted.sort_unstable();
        for &(a, b) in &sorted {
            let (f, g) = (he[&(a, b)], he[&(b, a)]);
            let cosh = ((1.0 + normals[f].dot(normals[g])) * 0.5).max(0.0).sqrt();
            for (v, o) in [(a, b), (b, a)] {
                // Corner nearest this edge.
                let fc = &corner[&(f, v)];
                let gc = &corner[&(g, v)];
                let (s, e) = (if v == a { fc[fc.len() - 1] } else { fc[0] }, if v == a { gc[0] } else { gc[gc.len() - 1] });
                let (ps, pe) = (self.pos[s as usize], self.pos[e as usize]);
                let d = (p(o) - p(v)).normalize_or_zero();
                let c = p(v) + d * ((ps + pe) * 0.5 - p(v)).dot(d);
                let mut arc = vec![s];
                for i in 1..segs {
                    let t = i as f32 / segs as f32;
                    let (w0, w1, w2) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t) * cosh, t * t);
                    arc.push(self.add((ps * w0 + c * w1 + pe * w2) / (w0 + w1 + w2)));
                }
                arc.push(e);
                arcs.insert((v, o), arc);
            }
        }
        let (mats, tags): (Vec<u16>, Vec<u16>) = self.faces.iter().map(|f| (f.mat, f.tag)).unzip();
        let count = self.faces.len();
        for &(a, b) in &sorted {
            let f = he[&(a, b)];
            let (x, y) = (arcs[&(a, b)].clone(), arcs[&(b, a)].clone());
            for i in 0..segs {
                // The strip sits between the two faces: f side first.
                self.push_face(vec![x[i], x[i + 1], y[i + 1], y[i]], mats[f], tags[f], false);
            }
        }
        // Vertex patches.
        let mut vs: Vec<u32> = touched.into_iter().collect();
        vs.sort_unstable();
        let first_face: HashMap<u32, usize> = (0..count).flat_map(|f| self.faces[f].v.iter().map(move |v| (*v, f)).collect::<Vec<_>>()).collect();
        for v in vs {
            // Walk faces around v. In face f, the edge leaving v is (v, next); the face across it has
            // the half-edge (next, v).
            let start = first_face[&v];
            let mut f = start;
            let mut ring: Vec<u32> = Vec::new();
            let mut ns: Vec<Vec3> = Vec::new();
            let mut closed = false;
            for _ in 0..64 {
                let fv = &self.faces[f].v;
                let k = fv.iter().position(|x| *x == v).unwrap();
                let next = fv[(k + 1) % fv.len()];
                ns.push(normals[f]);
                ring.extend(corner[&(f, v)].iter());
                if let Some(arc) = arcs.get(&(v, next)) {
                    // Oriented so it starts at this face's corner.
                    if arc[0] == *ring.last().unwrap() { ring.extend(&arc[1..]) } else { ring.extend(arc.iter().rev().skip(1)) }
                }
                let Some(&g) = he.get(&(next, v)) else { break };
                f = g;
                if f == start {
                    closed = true;
                    break;
                }
            }
            ring.dedup();
            while ring.len() > 1 && ring[0] == *ring.last().unwrap() {
                ring.pop();
            }
            if !closed || ring.len() < 3 {
                continue;
            }
            // The walk is clockwise seen from outside.
            ring.reverse();
            let (mat, tag) = (mats[start], tags[start]);
            if segs == 1 || ring.len() <= 4 {
                self.push_face(ring, mat, tag, false);
                continue;
            }
            // Sphere tangent to the surrounding faces.
            let mut ata = Mat3::ZERO;
            let mut atb = Vec3::ZERO;
            for n in &ns {
                ata += Mat3::from_cols(*n * n.x, *n * n.y, *n * n.z);
                atb += *n * width;
            }
            let avg = ns.iter().sum::<Vec3>().normalize_or(Vec3::Y);
            let mean = ring.iter().map(|i| self.pos[*i as usize]).sum::<Vec3>() / ring.len() as f32;
            let det = ata.determinant();
            let sphere = (det > 1e-3).then(|| p(v) - ata.inverse() * atb).filter(|o| o.distance(p(v)) < width * 8.0);
            let project = |q: Vec3, r: f32| match sphere {
                Some(o) => o + (q - o).normalize_or(avg) * r,
                None => q,
            };
            let rad = |q: Vec3| sphere.map_or(0.0, |o| q.distance(o));
            let apex_dir = sphere.map_or(mean, |o| o + avg * width);
            let rings = (segs / 2).max(1);
            let mut prev = ring.clone();
            for r in 1..rings {
                let t = r as f32 / rings as f32;
                let cur: Vec<u32> = ring.iter().map(|i| { let q = self.pos[*i as usize]; let rr = rad(q) * (1.0 - t) + width * t; self.add(project(q.lerp(apex_dir, t), rr)) }).collect();
                for i in 0..ring.len() {
                    let j = (i + 1) % ring.len();
                    self.push_face(vec![prev[i], prev[j], cur[j], cur[i]], mat, tag, false);
                }
                prev = cur;
            }
            let apex = self.add(apex_dir);
            for i in 0..prev.len() {
                self.push_face(vec![prev[i], prev[(i + 1) % prev.len()], apex], mat, tag, false);
            }
        }
        for fi in 0..count {
            let old = std::mem::take(&mut self.faces[fi].v);
            let mut v: Vec<u32> = old.iter().flat_map(|v| corner[&(fi, *v)].clone()).collect();
            v.dedup();
            while v.len() > 1 && v[0] == *v.last().unwrap() {
                v.pop();
            }
            self.faces[fi].v = v;
        }
        let keep: Vec<bool> = self.faces.iter().map(|f| f.v.len() >= 3).collect();
        let mut it = keep.iter();
        self.faces.retain(|_| *it.next().unwrap());
        let mut it = keep.iter();
        self.sel.retain(|_| *it.next().unwrap());
        self.crease.clear();
        self.compact();
    }

    /// Catmull-Clark subdivision with semi-sharp creases.
    pub fn subdivide(&mut self, levels: u32) {
        for _ in 0..levels.min(6) {
            let he = self.half_edges();
            let nv = self.pos.len();
            let mut pos = self.pos.clone();
            let fp: Vec<Vec3> = (0..self.faces.len()).map(|f| self.center(f)).collect();
            let face_base = pos.len() as u32;
            pos.extend(&fp);
            let mut edges: Vec<Edge> = he.keys().map(|(a, b)| key(*a, *b)).collect();
            edges.sort_unstable();
            edges.dedup();
            let mut edge_id = HashMap::with_capacity(edges.len());
            let mut crease = HashMap::new();
            // Per-vertex accumulators: face points, edge midpoints, valence, creased neighbours.
            let mut acc = vec![(Vec3::ZERO, 0u32, Vec3::ZERO, 0u32); nv];
            let mut cr: Vec<Vec<(u32, f32)>> = vec![Vec::new(); nv];
            for (f, face) in self.faces.iter().enumerate() {
                for v in &face.v {
                    acc[*v as usize].0 += fp[f];
                    acc[*v as usize].1 += 1;
                }
            }
            for &(a, b) in &edges {
                let (pa, pb) = (self.pos[a as usize], self.pos[b as usize]);
                let mid = (pa + pb) * 0.5;
                let sharp = match (he.get(&(a, b)), he.get(&(b, a))) {
                    (Some(_), Some(_)) => self.crease.get(&(a, b)).copied().unwrap_or(0.0),
                    _ => f32::INFINITY,
                };
                let p = match (he.get(&(a, b)), he.get(&(b, a))) {
                    (Some(f), Some(g)) => ((pa + pb + fp[*f] + fp[*g]) * 0.25).lerp(mid, sharp.min(1.0)),
                    _ => mid,
                };
                let id = pos.len() as u32;
                pos.push(p);
                edge_id.insert((a, b), id);
                for (v, o) in [(a, b), (b, a)] {
                    acc[v as usize].2 += mid;
                    acc[v as usize].3 += 1;
                    if sharp > 0.0 {
                        cr[v as usize].push((o, sharp));
                    }
                }
                if sharp > 1.0 && sharp.is_finite() {
                    crease.insert(key(a, id), sharp - 1.0);
                    crease.insert(key(b, id), sharp - 1.0);
                }
            }
            for v in 0..nv {
                let (fs, fc, es, ec) = acc[v];
                if fc == 0 || ec == 0 {
                    continue;
                }
                let n = ec as f32;
                let p = self.pos[v];
                let smooth = (fs / fc as f32 + es / n * 2.0 + p * (n - 3.0)) / n;
                pos[v] = match cr[v].len() {
                    0 | 1 => smooth,
                    2 => {
                        let c = (self.pos[cr[v][0].0 as usize] + self.pos[cr[v][1].0 as usize] + p * 6.0) / 8.0;
                        smooth.lerp(c, ((cr[v][0].1.min(8.0) + cr[v][1].1.min(8.0)) * 0.5).min(1.0))
                    }
                    k => smooth.lerp(p, (cr[v].iter().map(|c| c.1.min(8.0)).sum::<f32>() / k as f32).min(1.0)),
                };
            }
            let mut faces = Vec::with_capacity(self.faces.len() * 4);
            let mut sel = Vec::with_capacity(self.faces.len() * 4);
            for (f, face) in self.faces.iter().enumerate() {
                let n = face.v.len();
                for k in 0..n {
                    let (a, v, b) = (face.v[(k + n - 1) % n], face.v[k], face.v[(k + 1) % n]);
                    faces.push(Face { v: vec![v, edge_id[&key(v, b)], face_base + f as u32, edge_id[&key(a, v)]], mat: face.mat, tag: face.tag });
                    sel.push(self.sel[f]);
                }
            }
            self.pos = pos;
            self.faces = faces;
            self.sel = sel;
            self.crease = crease;
        }
    }

    /// Splits every face crossed by the plane `n·p = d`, adding an edge loop there.
    pub fn cut(&mut self, n: Vec3, d: f32) {
        let n = n.normalize_or(Vec3::Y);
        let side: Vec<f32> = self.pos.iter().map(|p| { let s = n.dot(*p) - d; if s.abs() < 1e-5 { 0.0 } else { s } }).collect();
        let mut mids: HashMap<Edge, u32> = HashMap::new();
        let faces = std::mem::take(&mut self.faces);
        let sel = std::mem::take(&mut self.sel);
        for (f, s) in faces.into_iter().zip(sel) {
            let vs: Vec<f32> = f.v.iter().map(|v| side[*v as usize]).collect();
            if !(vs.iter().any(|x| *x > 0.0) && vs.iter().any(|x| *x < 0.0)) {
                self.faces.push(f);
                self.sel.push(s);
                continue;
            }
            let (mut above, mut below) = (Vec::new(), Vec::new());
            for k in 0..f.v.len() {
                let j = (k + 1) % f.v.len();
                let (a, b) = (f.v[k], f.v[j]);
                if vs[k] >= 0.0 {
                    above.push(a);
                }
                if vs[k] <= 0.0 {
                    below.push(a);
                }
                if vs[k] * vs[j] < 0.0 {
                    let id = *mids.entry(key(a, b)).or_insert_with(|| {
                        let (lo, hi) = key(a, b);
                        let t = side[lo as usize] / (side[lo as usize] - side[hi as usize]);
                        self.pos.push(self.pos[lo as usize].lerp(self.pos[hi as usize], t));
                        self.pos.len() as u32 - 1
                    });
                    above.push(id);
                    below.push(id);
                }
            }
            for v in [above, below] {
                if v.len() >= 3 {
                    self.faces.push(Face { v, mat: f.mat, tag: f.tag });
                    self.sel.push(s);
                }
            }
        }
        // Creases on split edges carry over to both halves.
        for (e, m) in mids {
            if let Some(w) = self.crease.remove(&e) {
                self.crease.insert(key(e.0, m), w);
                self.crease.insert(key(e.1, m), w);
            }
        }
    }

    /// Removes two selected faces and joins their outlines with a tunnel of quads.
    pub fn bridge(&mut self) -> Result<(), String> {
        let s = self.selected();
        let [f, g] = s[..] else { return Err(format!("bridge needs exactly two selected faces, {} are selected", s.len())) };
        let a = self.faces[f].v.clone();
        let mut b = self.faces[g].v.clone();
        if a.len() != b.len() {
            return Err(format!("bridge needs faces with equal vertex counts ({} and {})", a.len(), b.len()));
        }
        b.reverse();
        let n = a.len();
        let cost = |r: usize| (0..n).map(|i| self.pos[a[i] as usize].distance_squared(self.pos[b[(i + r) % n] as usize])).sum::<f32>();
        let r = (0..n).min_by(|x, y| cost(*x).total_cmp(&cost(*y))).unwrap();
        let (mat, tag) = (self.faces[f].mat, self.faces[f].tag);
        for i in 0..n {
            let j = (i + 1) % n;
            self.push_face(vec![a[i], a[j], b[(j + r) % n], b[(i + r) % n]], mat, tag, false);
        }
        self.delete_sel();
        Ok(())
    }

    pub fn paint_sel(&mut self, mat: &str) {
        let m = match self.mats.iter().position(|m| m == mat) {
            Some(i) => i,
            None => {
                self.mats.push(mat.to_string());
                self.mats.len() - 1
            }
        } as u16;
        for f in self.selected() {
            self.faces[f].mat = m;
        }
    }

    pub fn tag_sel(&mut self, tag: &str) {
        let m = match self.tags.iter().position(|m| m == tag) {
            Some(i) => i,
            None => {
                self.tags.push(tag.to_string());
                self.tags.len() - 1
            }
        } as u16;
        for f in self.selected() {
            self.faces[f].tag = m;
        }
    }

    /// Converts to a renderable mesh with box-projected UVs in metres.
    pub fn to_geo(&self, smooth_angle: f32) -> Geo {
        let mut g = Geo { mats: self.mats.clone(), ..Default::default() };
        for (fi, f) in self.faces.iter().enumerate() {
            let base = g.pos.len() as u32;
            let n = self.normal(fi);
            for v in &f.v {
                g.push_vertex(self.pos[*v as usize], n, Vec2::ZERO);
            }
            let p: Vec<Vec3> = f.v.iter().map(|v| self.pos[*v as usize]).collect();
            let tris: Vec<u32> = match p.len() {
                3 => vec![0, 1, 2],
                4 => {
                    // Split along the diagonal that keeps both halves facing the right way, shortest first.
                    let ok = |a: usize, b: usize, c: usize| (p[b] - p[a]).cross(p[c] - p[a]).dot(n) > 0.0;
                    let first = ok(0, 1, 2) && ok(0, 2, 3);
                    let second = ok(1, 2, 3) && ok(1, 3, 0);
                    if first && (!second || p[0].distance_squared(p[2]) <= p[1].distance_squared(p[3])) { vec![0, 1, 2, 0, 2, 3] } else { vec![1, 2, 3, 1, 3, 0] }
                }
                _ => {
                    let (u, v) = n.any_orthonormal_pair();
                    let flat: Vec<Vec2> = p.iter().map(|q| vec2((*q - p[0]).dot(u), (*q - p[0]).dot(v))).collect();
                    let mut t = prims::triangulate(&flat, &[]);
                    if u.cross(v).dot(n) < 0.0 {
                        t.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
                    }
                    t
                }
            };
            for t in tris.chunks_exact(3) {
                g.idx.extend(t.iter().map(|i| i + base));
                g.tri_mat.push(f.mat);
            }
        }
        g.fill_attributes();
        g.compact();
        crate::uv::box_project(&mut g, 1.0);
        g.compute_normals(smooth_angle);
        g
    }

    /// Turns edges into struts: scaffolds, cages, trusses, grilles.
    pub fn lattice(&self, radius: f32, sides: u32) -> Geo {
        let mut edges: Vec<Edge> = self.half_edges().keys().map(|(a, b)| key(*a, *b)).collect();
        edges.sort_unstable();
        edges.dedup();
        let mut g = Geo::new();
        for (a, b) in edges {
            g.merge(&prims::tube(&[self.pos[a as usize], self.pos[b as usize]], &|_| radius, sides, false, true));
        }
        for p in &self.pos {
            let mut s = prims::icosphere(radius * 1.02, 1);
            s.transform(Affine3A::from_translation(*p));
            g.merge(&s);
        }
        g
    }
}
