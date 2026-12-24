use crate::{Bvh, Geo, noise};
use glam::*;
use rayon::prelude::*;
use std::collections::HashMap;

impl Geo {
    /// Moves every vertex through `f`, then refreshes normals.
    pub fn warp(&mut self, f: impl Fn(Vec3) -> Vec3 + Sync, smooth: f32) {
        self.pos.par_iter_mut().for_each(|p| *p = f(*p));
        self.compute_normals(smooth);
    }

    /// Pushes welded vertices along their averaged normal, so split edges do not tear.
    pub fn displace(&mut self, amount: impl Fn(Vec3, Vec3) -> f32 + Sync, smooth: f32) {
        let (weld, avg) = self.welded_normals();
        let old = self.pos.clone();
        self.pos.par_iter_mut().enumerate().for_each(|(i, p)| {
            let w = weld[i] as usize;
            *p = old[i] + avg[w] * amount(old[w], avg[w]);
        });
        self.compute_normals(smooth);
    }

    /// Weld map plus the average normal at each representative vertex.
    pub fn welded_normals(&self) -> (Vec<u32>, Vec<Vec3>) {
        let weld = self.weld_map(self.default_eps());
        let mut avg = vec![Vec3::ZERO; self.pos.len()];
        for (i, w) in weld.iter().enumerate() {
            avg[*w as usize] += self.nrm[i];
        }
        avg.iter_mut().for_each(|n| *n = n.normalize_or_zero());
        (weld, avg)
    }

    /// Rotates progressively around `axis`: `deg` degrees per metre.
    pub fn twist(&mut self, axis: usize, deg: f32) {
        self.deform(|p| {
            let a = (p[axis] * deg).to_radians();
            Quat::from_axis_angle(Vec3::AXES[axis], a) * p
        });
    }

    /// Curls the mesh lying along `axis` toward `toward` so its full length spans `deg` degrees.
    pub fn bend(&mut self, axis: usize, toward: usize, deg: f32) {
        let (lo, hi) = self.bounds();
        let len = hi[axis] - lo[axis];
        let total = deg.to_radians();
        if len <= 0.0 || total.abs() < 1e-5 || axis == toward {
            return;
        }
        let r = len / total;
        self.deform(|p| {
            let a = (p[axis] - lo[axis]) / len * total;
            let k = r - p[toward];
            let mut q = p;
            q[axis] = lo[axis] + k * a.sin();
            q[toward] = r - k * a.cos();
            q
        });
    }

    /// Scales the cross-section from `a` at the low end of `axis` to `b` at the high end.
    pub fn taper(&mut self, axis: usize, a: f32, b: f32) {
        let (lo, hi) = self.bounds();
        let len = (hi[axis] - lo[axis]).max(1e-9);
        self.deform(|p| {
            let k = a + (b - a) * ((p[axis] - lo[axis]) / len);
            let mut q = p * k;
            q[axis] = p[axis];
            q
        });
    }

    /// Applies a smooth deformation and carries normals through its Jacobian, so hard edges and
    /// smoothing survive exactly.
    pub fn deform(&mut self, f: impl Fn(Vec3) -> Vec3 + Sync) {
        let (lo, hi) = self.bounds();
        let e = ((hi - lo).length() * 1e-3).max(1e-5);
        self.pos.par_iter_mut().zip(self.nrm.par_iter_mut()).for_each(|(p, n)| {
            let j = Mat3::from_cols((f(*p + Vec3::X * e) - f(*p - Vec3::X * e)) / (2.0 * e), (f(*p + Vec3::Y * e) - f(*p - Vec3::Y * e)) / (2.0 * e), (f(*p + Vec3::Z * e) - f(*p - Vec3::Z * e)) / (2.0 * e));
            let d = j.determinant();
            if d.abs() > 1e-12 {
                *n = (j.inverse().transpose() * *n).normalize_or(*n);
            }
            *p = f(*p);
        });
    }

    /// Splits each triangle into four, keeping the shape. Use before deforming coarse meshes.
    pub fn subdivide(&mut self, levels: u32) {
        for _ in 0..levels.min(6) {
            let mut mid: HashMap<(u32, u32), u32> = HashMap::new();
            let src = std::mem::take(&mut self.idx);
            let mats = std::mem::take(&mut self.tri_mat);
            for (t, tri) in src.chunks_exact(3).enumerate() {
                let m = [0, 1, 2].map(|k| {
                    let (a, b) = (tri[k], tri[(k + 1) % 3]);
                    *mid.entry((a.min(b), a.max(b))).or_insert_with(|| self.lerp_vertex(a as usize, b as usize, 0.5))
                });
                for f in [[tri[0], m[0], m[2]], [tri[1], m[1], m[0]], [tri[2], m[2], m[1]], m] {
                    self.idx.extend(f);
                    self.tri_mat.push(mats[t]);
                }
            }
        }
    }

    /// Splits edges longer than `max_len` until none remain.
    pub fn subdivide_to(&mut self, max_len: f32) {
        for _ in 0..12 {
            let weld = self.weld_map(self.default_eps());
            let mut mid: HashMap<(u32, u32), u32> = HashMap::new();
            let src = std::mem::take(&mut self.idx);
            let mats = std::mem::take(&mut self.tri_mat);
            let mut changed = false;
            for (t, tri) in src.chunks_exact(3).enumerate() {
                let len = |k: usize| self.pos[tri[k] as usize].distance(self.pos[tri[(k + 1) % 3] as usize]);
                // Longest edge, with ties broken on welded ids so both neighbours agree.
                let key = |k: usize| {
                    let (a, b) = (weld[tri[k] as usize], weld[tri[(k + 1) % 3] as usize]);
                    (len(k), a.min(b), a.max(b))
                };
                let k = (0..3).max_by(|a, b| key(*a).partial_cmp(&key(*b)).unwrap()).unwrap();
                if len(k) <= max_len {
                    self.idx.extend(tri);
                    self.tri_mat.push(mats[t]);
                    continue;
                }
                changed = true;
                let (a, b, c) = (tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]);
                let m = *mid.entry((a.min(b), a.max(b))).or_insert_with(|| self.lerp_vertex(a as usize, b as usize, 0.5));
                self.idx.extend([a, m, c, m, b, c]);
                self.tri_mat.extend([mats[t]; 2]);
            }
            if !changed || self.tri_count() > 4_000_000 {
                break;
            }
        }
    }

    pub fn lerp_vertex(&mut self, a: usize, b: usize, t: f32) -> u32 {
        self.pos.push(self.pos[a].lerp(self.pos[b], t));
        self.nrm.push(self.nrm[a].lerp(self.nrm[b], t).normalize_or(self.nrm[a]));
        self.uv.push(self.uv[a].lerp(self.uv[b], t));
        self.col.push(self.col[a].lerp(self.col[b], t));
        self.mask.push(self.mask[a].lerp(self.mask[b], t));
        if !self.joints.is_empty() {
            let mut w: Vec<(u16, f32)> = Vec::with_capacity(8);
            for (v, k) in [(a, 1.0 - t), (b, t)] {
                for i in 0..4 {
                    let (j, x) = (self.joints[v][i], self.weights[v][i] * k);
                    match w.iter_mut().find(|e| e.0 == j) {
                        Some(e) => e.1 += x,
                        None => w.push((j, x)),
                    }
                }
            }
            let (j, x) = crate::skin::top4(w);
            self.joints.push(j);
            self.weights.push(x);
        }
        self.pos.len() as u32 - 1
    }

    /// Volume-preserving smoothing (Taubin).
    pub fn relax(&mut self, iterations: u32, strength: f32, smooth: f32) {
        let weld = self.weld_map(self.default_eps());
        let mut adj: Vec<Vec<u32>> = vec![Vec::new(); self.pos.len()];
        for t in self.idx.chunks_exact(3) {
            let v = [weld[t[0] as usize], weld[t[1] as usize], weld[t[2] as usize]];
            for k in 0..3 {
                for o in [v[(k + 1) % 3], v[(k + 2) % 3]] {
                    if o != v[k] && !adj[v[k] as usize].contains(&o) {
                        adj[v[k] as usize].push(o);
                    }
                }
            }
        }
        let l = strength.clamp(0.0, 1.0) * 0.6;
        for i in 0..iterations * 2 {
            let k = if i % 2 == 0 { l } else { -l * 1.06 };
            let next: Vec<Vec3> = (0..self.pos.len())
                .into_par_iter()
                .map(|i| {
                    let a = &adj[i];
                    if a.is_empty() {
                        return self.pos[i];
                    }
                    let avg = a.iter().map(|j| self.pos[*j as usize]).sum::<Vec3>() / a.len() as f32;
                    self.pos[i] + (avg - self.pos[i]) * k
                })
                .collect();
            self.pos = next;
        }
        let snapped: Vec<Vec3> = (0..self.pos.len()).map(|i| self.pos[weld[i] as usize]).collect();
        self.pos = snapped;
        self.compute_normals(smooth);
    }

    /// Adds a mirrored copy across the plane through the origin with the given normal axis.
    pub fn mirror(&mut self, axis: usize) {
        let mut m = self.clone();
        let mut s = Vec3::ONE;
        s[axis] = -1.0;
        m.transform(Affine3A::from_scale(s));
        // Left/right bones swap sides.
        for b in &mut m.bones {
            *b = crate::skin::mirror_name(b);
        }
        self.merge(&m);
    }

    /// Repeats the mesh `n` times, stepping by `offset`.
    pub fn array(&mut self, n: u32, offset: Vec3) {
        let src = self.clone();
        for i in 1..n {
            let mut c = src.clone();
            c.transform(Affine3A::from_translation(offset * i as f32));
            self.merge(&c);
        }
    }

    /// Repeats the mesh `n` times around `axis` over `deg` degrees.
    pub fn radial(&mut self, n: u32, axis: usize, deg: f32) {
        let src = self.clone();
        let full = (deg.abs() - 360.0).abs() < 1e-3;
        let step = deg / if full { n } else { n.saturating_sub(1).max(1) } as f32;
        for i in 1..n {
            let mut c = src.clone();
            c.transform(Affine3A::from_axis_angle(Vec3::AXES[axis], (step * i as f32).to_radians()));
            self.merge(&c);
        }
    }

    /// Turns a surface into a shell of the given thickness, growing inward.
    pub fn solidify(&mut self, thickness: f32) {
        let (weld, avg) = self.welded_normals();
        let n = self.pos.len() as u32;
        let mut inner = self.clone();
        for (i, p) in inner.pos.iter_mut().enumerate() {
            *p -= avg[weld[i] as usize] * thickness;
        }
        inner.flip();
        // Wall quads along open edges.
        let mut edges: HashMap<(u32, u32), (u32, u32, u16, i32)> = HashMap::new();
        for (t, tri) in self.idx.chunks_exact(3).enumerate() {
            for k in 0..3 {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                let (wa, wb) = (weld[a as usize], weld[b as usize]);
                edges.entry((wa.min(wb), wa.max(wb))).or_insert((a, b, self.tri_mat[t], 0)).3 += 1;
            }
        }
        let mut open: Vec<_> = edges.into_values().filter(|e| e.3 == 1).collect();
        open.sort_unstable();
        self.merge(&inner);
        for (a, b, m, _) in open {
            self.idx.extend([a, a + n, b + n, a, b + n, b]);
            self.tri_mat.extend([m; 2]);
        }
        self.compute_normals(40.0);
    }

    /// Bakes ambient occlusion and edge wear into `mask`. Materials read them as `c.ao` and `c.edge`,
    /// which drive dirt in crevices and worn paint on corners.
    pub fn bake_masks(&mut self, rays: u32, distance: f32) {
        let bvh = Bvh::new(self);
        let (lo, hi) = self.bounds();
        let size = (hi - lo).length();
        let dist = if distance > 0.0 { distance } else { size * 0.35 };
        let bias = size * 1e-4;
        let mut rng = noise::Rng::new(7);
        let dirs: Vec<Vec3> = (0..rays.max(8)).map(|_| rng.dir()).collect();
        let (weld, avg) = self.welded_normals();
        let ao: Vec<f32> = (0..self.pos.len())
            .into_par_iter()
            .map(|i| {
                if weld[i] as usize != i {
                    return 1.0;
                }
                let n = avg[i];
                let o = self.pos[i] + n * bias;
                let (mut open, mut total) = (0.0, 0.0);
                for d in &dirs {
                    // Cosine-weighted hemisphere: offset the sphere sample by the normal.
                    let d = (*d + n * 1.001).normalize_or(n);
                    total += 1.0;
                    open += match bvh.raycast(o, d, dist) {
                        Some(h) => (h.t / dist).powf(0.7).min(1.0),
                        None => 1.0,
                    };
                }
                open / total
            })
            .collect();
        // Mean signed bend across each vertex's edges.
        let mut bend = vec![(0.0f32, 0.0f32); self.pos.len()];
        for t in self.idx.chunks_exact(3) {
            for k in 0..3 {
                let (a, b) = (weld[t[k] as usize] as usize, weld[t[(k + 1) % 3] as usize] as usize);
                let d = self.pos[b] - self.pos[a];
                let l = d.length();
                if l > 1e-9 {
                    let c = (avg[b] - avg[a]).dot(d / l);
                    bend[a].0 += c;
                    bend[a].1 += 1.0;
                    bend[b].0 += c;
                    bend[b].1 += 1.0;
                }
            }
        }
        for i in 0..self.pos.len() {
            let w = weld[i] as usize;
            let c = if bend[w].1 > 0.0 { bend[w].0 / bend[w].1 } else { 0.0 };
            self.mask[i] = vec2(ao[w], (0.5 + c * 0.9).clamp(0.0, 1.0));
        }
        self.keep_wear_on_edges(size * 0.03);
    }

    /// Masks live on corners, so a large face whose corners are all worn would look worn all over. Such
    /// faces get corners of their own with the wear taken out; the bevels around them keep theirs.
    fn keep_wear_on_edges(&mut self, wide: f32) {
        let mut own: HashMap<(u32, u8), u32> = HashMap::new();
        for t in 0..self.tri_count() {
            let c = [self.idx[t * 3], self.idx[t * 3 + 1], self.idx[t * 3 + 2]];
            let p = c.map(|i| self.pos[i as usize]);
            let long = p[0].distance(p[1]).max(p[1].distance(p[2])).max(p[2].distance(p[0]));
            let height = (p[1] - p[0]).cross(p[2] - p[0]).length() / long.max(1e-9);
            if height <= wide { continue; }
            // In steps, so that neighbours of similar size still share corners.
            let step = ((wide / height) * 8.0).round() as u8;
            for (k, v) in c.into_iter().enumerate() {
                if (self.mask[v as usize].y - 0.5).abs() < 0.02 { continue; }
                let n = *own.entry((v, step)).or_insert_with(|| {
                    let n = self.lerp_vertex(v as usize, v as usize, 0.0);
                    self.mask[n as usize].y = 0.5 + (self.mask[v as usize].y - 0.5) * step as f32 / 8.0;
                    n
                });
                self.idx[t * 3 + k] = n;
            }
        }
    }

    /// Fractal noise displacement with deterministic parameters.
    pub fn roughen(&mut self, amp: f32, scale: f32, octaves: u32, seed: u32, ridged: bool, smooth: f32) {
        let f = 1.0 / scale.max(1e-6);
        self.displace(|p, _| amp * if ridged { noise::ridged(p * f, octaves, 0.5, 2.0, seed) * 2.0 - 1.0 } else { noise::fbm(p * f, octaves, 0.5, 2.0, seed) }, smooth);
    }

    /// Evenly distributed random surface points: `(position, normal, triangle)`.
    pub fn scatter_points(&self, count: usize, seed: u64) -> Vec<(Vec3, Vec3, u32)> {
        let mut cum = Vec::with_capacity(self.tri_count());
        let mut total = 0.0;
        for t in 0..self.tri_count() {
            let [a, b, c] = self.tri(t);
            total += (b - a).cross(c - a).length();
            cum.push(total);
        }
        if total <= 0.0 {
            return Vec::new();
        }
        let mut rng = noise::Rng::new(seed);
        (0..count)
            .map(|_| {
                let x = rng.f32() * total;
                let t = cum.partition_point(|c| *c < x).min(cum.len() - 1);
                let (mut u, mut v) = (rng.f32(), rng.f32());
                if u + v > 1.0 {
                    (u, v) = (1.0 - u, 1.0 - v);
                }
                let [a, b, c] = self.tri(t);
                let i = [0, 1, 2].map(|k| self.idx[t * 3 + k] as usize);
                let n = self.nrm[i[0]] * (1.0 - u - v) + self.nrm[i[1]] * u + self.nrm[i[2]] * v;
                (a + (b - a) * u + (c - a) * v, n.normalize_or(Vec3::Y), t as u32)
            })
            .collect()
    }
}
