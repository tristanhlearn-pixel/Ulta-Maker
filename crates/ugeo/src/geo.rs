use glam::*;
use rayon::prelude::*;
use std::collections::HashMap;

/// An indexed triangle mesh with full vertex attributes and one material name per triangle.
///
/// `nrm`, `uv`, `col` and `mask` always have the same length as `pos`. `joints`/`weights` are either
/// empty (not skinned) or full length, indexing into `bones`.
#[derive(Clone, Debug, Default)]
pub struct Geo {
    pub pos: Vec<Vec3>,
    pub nrm: Vec<Vec3>,
    pub uv: Vec<Vec2>,
    /// Linear RGBA vertex colour, multiplied into the material's albedo.
    pub col: Vec<Vec4>,
    /// Baked shading masks: x = ambient occlusion (1 = open), y = edge wear (0.5 = flat, 1 = convex, 0 = cavity).
    pub mask: Vec<Vec2>,
    pub idx: Vec<u32>,
    pub tri_mat: Vec<u16>,
    pub mats: Vec<String>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<Vec4>,
    pub bones: Vec<String>,
}

pub const NEUTRAL_MASK: Vec2 = Vec2::new(1.0, 0.5);

/// Hash key for welding: positions within `eps` land in the same or a neighbouring cell.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Cell(i64, i64, i64);

impl Geo {
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a mesh from raw positions and indices; normals are computed.
    pub fn from_tris(pos: Vec<Vec3>, idx: Vec<u32>) -> Self {
        let mut g = Geo { pos, idx, ..Default::default() };
        g.fill_attributes();
        g.compute_normals(40.0);
        g
    }

    pub fn tri_count(&self) -> usize {
        self.idx.len() / 3
    }

    pub fn is_empty(&self) -> bool {
        self.idx.is_empty()
    }

    pub fn is_skinned(&self) -> bool {
        !self.joints.is_empty()
    }

    /// Pads every attribute to the vertex count and drops degenerate triangles.
    pub fn fill_attributes(&mut self) {
        let n = self.pos.len();
        self.nrm.resize(n, Vec3::Y);
        self.uv.resize(n, Vec2::ZERO);
        self.col.resize(n, Vec4::ONE);
        self.mask.resize(n, NEUTRAL_MASK);
        if !self.joints.is_empty() || !self.weights.is_empty() {
            self.joints.resize(n, [0; 4]);
            self.weights.resize(n, Vec4::X);
        }
        self.tri_mat.resize(self.idx.len() / 3, 0);
        if self.mats.is_empty() {
            self.mats.push(String::new());
        }
    }

    pub fn push_vertex(&mut self, pos: Vec3, nrm: Vec3, uv: Vec2) -> u32 {
        self.pos.push(pos);
        self.nrm.push(nrm);
        self.uv.push(uv);
        self.col.push(Vec4::ONE);
        self.mask.push(NEUTRAL_MASK);
        self.pos.len() as u32 - 1
    }

    pub fn push_tri(&mut self, a: u32, b: u32, c: u32) {
        self.idx.extend([a, b, c]);
        self.tri_mat.push(0);
        if self.mats.is_empty() {
            self.mats.push(String::new());
        }
    }

    pub fn push_quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.push_tri(a, b, c);
        self.push_tri(a, c, d);
    }

    pub fn tri(&self, t: usize) -> [Vec3; 3] {
        [0, 1, 2].map(|k| self.pos[self.idx[t * 3 + k] as usize])
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        if self.pos.is_empty() {
            return (Vec3::ZERO, Vec3::ZERO);
        }
        self.pos.iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), p| (a.min(*p), b.max(*p)))
    }

    pub fn area(&self) -> f32 {
        (0..self.tri_count())
            .map(|t| {
                let [a, b, c] = self.tri(t);
                (b - a).cross(c - a).length() * 0.5
            })
            .sum()
    }

    /// Signed volume; only meaningful for closed meshes.
    pub fn volume(&self) -> f32 {
        (0..self.tri_count())
            .map(|t| {
                let [a, b, c] = self.tri(t);
                a.dot(b.cross(c)) as f64 / 6.0
            })
            .sum::<f64>() as f32
    }

    /// Assigns one material to the whole mesh.
    pub fn set_material(&mut self, name: &str) {
        self.mats = vec![name.to_string()];
        self.tri_mat.iter_mut().for_each(|m| *m = 0);
        self.tri_mat.resize(self.tri_count(), 0);
    }

    pub fn material_slot(&mut self, name: &str) -> u16 {
        if let Some(i) = self.mats.iter().position(|m| m == name) {
            return i as u16;
        }
        self.mats.push(name.to_string());
        self.mats.len() as u16 - 1
    }

    pub fn set_color(&mut self, c: Vec4) {
        self.col.iter_mut().for_each(|x| *x = c);
    }

    /// Appends another mesh, remapping materials and bones by name.
    pub fn merge(&mut self, other: &Geo) {
        if other.pos.is_empty() {
            return;
        }
        if self.pos.is_empty() {
            *self = other.clone();
            return;
        }
        let base = self.pos.len() as u32;
        let mat_map: Vec<u16> = other.mats.iter().map(|m| self.material_slot(m)).collect();
        if self.is_skinned() || other.is_skinned() {
            if !self.is_skinned() {
                // An unskinned part joined to a skinned one follows the skeleton root.
                self.joints = vec![[0; 4]; self.pos.len()];
                self.weights = vec![Vec4::X; self.pos.len()];
            }
            if other.is_skinned() {
                let bone_map: Vec<u16> = other
                    .bones
                    .iter()
                    .map(|b| match self.bones.iter().position(|x| x == b) {
                        Some(i) => i as u16,
                        None => {
                            self.bones.push(b.clone());
                            self.bones.len() as u16 - 1
                        }
                    })
                    .collect();
                self.joints.extend(other.joints.iter().map(|j| j.map(|k| bone_map.get(k as usize).copied().unwrap_or(0))));
                self.weights.extend(&other.weights);
            } else {
                self.joints.extend(std::iter::repeat_n([0; 4], other.pos.len()));
                self.weights.extend(std::iter::repeat_n(Vec4::X, other.pos.len()));
            }
        }
        self.pos.extend(&other.pos);
        self.nrm.extend(&other.nrm);
        self.uv.extend(&other.uv);
        self.col.extend(&other.col);
        self.mask.extend(&other.mask);
        self.idx.extend(other.idx.iter().map(|i| i + base));
        self.tri_mat.extend(other.tri_mat.iter().map(|m| mat_map.get(*m as usize).copied().unwrap_or(0)));
    }

    pub fn transform(&mut self, m: Affine3A) {
        let normal = Mat3A::from(m.matrix3).inverse().transpose();
        self.pos.par_iter_mut().for_each(|p| *p = m.transform_point3(*p));
        self.nrm.par_iter_mut().for_each(|n| *n = (normal * Vec3A::from(*n)).normalize_or_zero().into());
        if m.matrix3.determinant() < 0.0 {
            self.flip_winding();
        }
    }

    pub fn flip_winding(&mut self) {
        self.idx.par_chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
    }

    /// Turns the mesh inside out.
    pub fn flip(&mut self) {
        self.flip_winding();
        self.nrm.iter_mut().for_each(|n| *n = -*n);
    }

    /// Maps each vertex to a representative vertex at the same position.
    pub fn weld_map(&self, eps: f32) -> Vec<u32> {
        let inv = 1.0 / eps.max(1e-9) as f64;
        let key = |p: Vec3| Cell((p.x as f64 * inv).round() as i64, (p.y as f64 * inv).round() as i64, (p.z as f64 * inv).round() as i64);
        let mut cells: HashMap<Cell, Vec<u32>> = HashMap::with_capacity(self.pos.len());
        let mut map = Vec::with_capacity(self.pos.len());
        let eps2 = eps * eps;
        for (i, p) in self.pos.iter().enumerate() {
            let k = key(*p);
            let mut found = None;
            'search: for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(list) = cells.get(&Cell(k.0 + dx, k.1 + dy, k.2 + dz)) {
                            for &j in list {
                                if self.pos[j as usize].distance_squared(*p) <= eps2 {
                                    found = Some(j);
                                    break 'search;
                                }
                            }
                        }
                    }
                }
            }
            match found {
                Some(j) => map.push(j),
                None => {
                    cells.entry(k).or_default().push(i as u32);
                    map.push(i as u32);
                }
            }
        }
        map
    }

    /// A weld tolerance suited to the mesh's size.
    pub fn default_eps(&self) -> f32 {
        let (a, b) = self.bounds();
        ((b - a).length() * 1e-6).max(1e-6)
    }

    /// Recomputes normals, splitting vertices where faces meet at more than `angle` degrees.
    /// Normals are weighted by face area and corner angle, so large flat faces stay flat next to
    /// small bevels.
    pub fn compute_normals(&mut self, angle: f32) {
        self.fill_attributes();
        let tris = self.tri_count();
        if tris == 0 {
            return;
        }
        let weld = self.weld_map(self.default_eps());
        let face: Vec<(Vec3, f32)> = (0..tris)
            .into_par_iter()
            .map(|t| {
                let [a, b, c] = self.tri(t);
                let n = (b - a).cross(c - a);
                let l = n.length();
                (if l > 0.0 { n / l } else { Vec3::ZERO }, l * 0.5)
            })
            .collect();
        // Triangles touching each welded position, in compressed form.
        let mut start = vec![0u32; self.pos.len() + 1];
        for &i in &self.idx {
            start[weld[i as usize] as usize + 1] += 1;
        }
        for i in 1..start.len() {
            start[i] += start[i - 1];
        }
        let mut fill = start.clone();
        let mut touching = vec![0u32; self.idx.len()];
        for (c, &i) in self.idx.iter().enumerate() {
            let w = weld[i as usize] as usize;
            touching[fill[w] as usize] = c as u32;
            fill[w] += 1;
        }
        let corner_angle = |c: usize| {
            let t = c / 3;
            let p = self.tri(t);
            let k = c % 3;
            let (a, b) = ((p[(k + 1) % 3] - p[k]).normalize_or_zero(), (p[(k + 2) % 3] - p[k]).normalize_or_zero());
            a.dot(b).clamp(-1.0, 1.0).acos()
        };
        let limit = angle.clamp(0.0, 180.0).to_radians().cos() - 1e-5;
        let corner_normals: Vec<Vec3> = (0..self.idx.len())
            .into_par_iter()
            .map(|c| {
                let w = weld[self.idx[c] as usize] as usize;
                let own = face[c / 3].0;
                let mut sum = Vec3::ZERO;
                for &o in &touching[start[w] as usize..start[w + 1] as usize] {
                    let (n, area) = face[o as usize / 3];
                    if o as usize / 3 == c / 3 || own == Vec3::ZERO || n.dot(own) >= limit {
                        sum += n * area * corner_angle(o as usize);
                    }
                }
                let n = sum.normalize_or_zero();
                if n == Vec3::ZERO { own } else { n }
            })
            .collect();
        self.rebuild_corners(|_, c| corner_normals[c]);
    }

    /// Rebuilds the vertex buffer from per-corner normals, sharing identical vertices.
    pub fn rebuild_corners(&mut self, normal: impl Fn(&Geo, usize) -> Vec3) {
        #[derive(PartialEq, Eq, Hash)]
        struct Key(u32, [i32; 3]);
        let mut map: HashMap<Key, u32> = HashMap::with_capacity(self.pos.len());
        let mut out = Geo { mats: std::mem::take(&mut self.mats), tri_mat: std::mem::take(&mut self.tri_mat), bones: std::mem::take(&mut self.bones), ..Default::default() };
        out.idx.reserve(self.idx.len());
        for c in 0..self.idx.len() {
            let v = self.idx[c];
            let n = normal(self, c);
            let q = (n * 1024.0).round().as_ivec3().to_array();
            let id = *map.entry(Key(v, q)).or_insert_with(|| {
                let i = v as usize;
                out.pos.push(self.pos[i]);
                out.nrm.push(n);
                out.uv.push(self.uv[i]);
                out.col.push(self.col[i]);
                out.mask.push(self.mask[i]);
                if !self.joints.is_empty() {
                    out.joints.push(self.joints[i]);
                    out.weights.push(self.weights[i]);
                }
                out.pos.len() as u32 - 1
            });
            out.idx.push(id);
        }
        *self = out;
    }

    /// Hard-edged look: every triangle gets its own normal.
    pub fn flat(&mut self) {
        self.compute_normals(0.0);
    }

    /// Drops unused vertices and degenerate triangles.
    pub fn compact(&mut self) {
        self.fill_attributes();
        let mut remap = vec![u32::MAX; self.pos.len()];
        let mut order = Vec::new();
        let mut idx = Vec::with_capacity(self.idx.len());
        let mut tri_mat = Vec::with_capacity(self.tri_mat.len());
        for t in 0..self.tri_count() {
            let v = [self.idx[t * 3], self.idx[t * 3 + 1], self.idx[t * 3 + 2]];
            let [a, b, c] = self.tri(t);
            // Zero-area slivers between three distinct points stay: they seal T-junctions.
            if a == b || b == c || a == c {
                continue;
            }
            for i in v {
                if remap[i as usize] == u32::MAX {
                    remap[i as usize] = order.len() as u32;
                    order.push(i as usize);
                }
                idx.push(remap[i as usize]);
            }
            tri_mat.push(self.tri_mat[t]);
        }
        self.pick_vertices(&order);
        self.idx = idx;
        self.tri_mat = tri_mat;
    }

    /// Replaces the vertex buffer with the given source vertices, in order.
    pub fn pick_vertices(&mut self, order: &[usize]) {
        fn pick<T: Copy>(v: &mut Vec<T>, order: &[usize]) {
            if !v.is_empty() {
                *v = order.iter().map(|&i| v[i]).collect();
            }
        }
        pick(&mut self.pos, order);
        pick(&mut self.nrm, order);
        pick(&mut self.uv, order);
        pick(&mut self.col, order);
        pick(&mut self.mask, order);
        pick(&mut self.joints, order);
        pick(&mut self.weights, order);
    }

    /// Splits by material: `(name, mesh)` for each material that has triangles.
    pub fn split_by_material(&self) -> Vec<(String, Geo)> {
        (0..self.mats.len())
            .filter_map(|m| {
                let g = self.filter_tris(|t| self.tri_mat[t] as usize == m);
                (!g.is_empty()).then(|| {
                    let mut g = g;
                    g.set_material(&self.mats[m]);
                    (self.mats[m].clone(), g)
                })
            })
            .collect()
    }

    pub fn filter_tris(&self, keep: impl Fn(usize) -> bool) -> Geo {
        let mut g = self.clone();
        g.idx.clear();
        g.tri_mat.clear();
        for t in 0..self.tri_count() {
            if keep(t) {
                g.idx.extend(&self.idx[t * 3..t * 3 + 3]);
                g.tri_mat.push(self.tri_mat[t]);
            }
        }
        g.compact();
        g
    }

    /// Splits into connected pieces.
    pub fn split_loose(&self) -> Vec<Geo> {
        let weld = self.weld_map(self.default_eps());
        let mut parent: Vec<u32> = (0..self.pos.len() as u32).collect();
        fn find(p: &mut [u32], mut i: u32) -> u32 {
            while p[i as usize] != i {
                p[i as usize] = p[p[i as usize] as usize];
                i = p[i as usize];
            }
            i
        }
        for t in self.idx.chunks_exact(3) {
            let a = find(&mut parent, weld[t[0] as usize]);
            for &o in &t[1..] {
                let b = find(&mut parent, weld[o as usize]);
                parent[b as usize] = a;
            }
        }
        let mut groups: Vec<(u32, Vec<usize>)> = Vec::new();
        let mut lookup: HashMap<u32, usize> = HashMap::new();
        for t in 0..self.tri_count() {
            let root = find(&mut parent, weld[self.idx[t * 3] as usize]);
            let g = *lookup.entry(root).or_insert_with(|| {
                groups.push((root, Vec::new()));
                groups.len() - 1
            });
            groups[g].1.push(t);
        }
        groups
            .into_iter()
            .map(|(_, tris)| {
                let set: std::collections::HashSet<usize> = tris.into_iter().collect();
                self.filter_tris(|t| set.contains(&t))
            })
            .collect()
    }

    /// Number of edges used by exactly one triangle. Zero means watertight.
    pub fn open_edges(&self) -> usize {
        let weld = self.weld_map(self.default_eps());
        let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
        for t in self.idx.chunks_exact(3) {
            let v = [weld[t[0] as usize], weld[t[1] as usize], weld[t[2] as usize]];
            if v[0] == v[1] || v[1] == v[2] || v[2] == v[0] {
                continue;
            }
            for k in 0..3 {
                let (a, b) = (v[k], v[(k + 1) % 3]);
                if a < b { *edges.entry((a, b)).or_default() += 1 } else { *edges.entry((b, a)).or_default() -= 1 }
            }
        }
        edges.values().filter(|c| **c != 0).count()
    }

    pub fn validate(&self) -> Result<(), String> {
        let n = self.pos.len();
        for (name, len) in [("nrm", self.nrm.len()), ("uv", self.uv.len()), ("col", self.col.len()), ("mask", self.mask.len())] {
            if len != n {
                return Err(format!("{name} has {len} entries for {n} vertices"));
            }
        }
        if let Some(i) = self.idx.iter().find(|i| **i as usize >= n) {
            return Err(format!("index {i} is out of range ({n} vertices)"));
        }
        if self.tri_mat.len() != self.tri_count() {
            return Err("tri_mat length mismatch".into());
        }
        if let Some(i) = self.pos.iter().position(|p| !p.is_finite()) {
            return Err(format!("vertex {i} has a non-finite position"));
        }
        Ok(())
    }
}
