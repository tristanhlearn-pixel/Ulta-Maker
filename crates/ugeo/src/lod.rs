use crate::Geo;
use glam::*;
use meshopt::{SimplifyOptions, VertexDataAdapter};

impl Geo {
    /// Reduces the mesh to about `ratio` of its triangles without exceeding `max_error` (fraction of
    /// the mesh's size). Seams, materials, normals, colours and skinning are respected.
    pub fn simplify(&self, ratio: f32, max_error: f32, aggressive: bool) -> Geo {
        if self.is_empty() || ratio >= 1.0 {
            return self.clone();
        }
        let mut out = self.clone();
        out.idx.clear();
        out.tri_mat.clear();
        // Normals and colours take part in the error metric so shading stays put.
        let attrs: Vec<f32> = (0..self.pos.len()).flat_map(|i| { let (n, c) = (self.nrm[i], self.col[i]); [n.x, n.y, n.z, c.x, c.y, c.z] }).collect();
        let weights = [0.5, 0.5, 0.5, 0.4, 0.4, 0.4];
        let data = VertexDataAdapter::new(meshopt::typed_to_bytes(&self.pos), 12, 0).expect("tightly packed positions");
        // Vertices used by more than one material must not move or gaps would open between them.
        let weld = self.weld_map(self.default_eps());
        let mut owner = vec![u16::MAX; self.pos.len()];
        let mut lock = vec![false; self.pos.len()];
        for (c, &i) in self.idx.iter().enumerate() {
            let (w, m) = (weld[i as usize] as usize, self.tri_mat[c / 3]);
            if owner[w] == u16::MAX {
                owner[w] = m;
            } else if owner[w] != m {
                lock[w] = true;
            }
        }
        let lock: Vec<bool> = (0..self.pos.len()).map(|i| lock[weld[i] as usize]).collect();
        for m in 0..self.mats.len() as u16 {
            let idx: Vec<u32> = self.idx.chunks_exact(3).zip(&self.tri_mat).filter(|(_, x)| **x == m).flat_map(|(t, _)| t.iter().copied()).collect();
            if idx.is_empty() {
                continue;
            }
            let target = ((idx.len() as f32 * ratio) as usize / 3).max(1) * 3;
            let mut opts = SimplifyOptions::None;
            if aggressive {
                opts |= SimplifyOptions::Prune;
            }
            let mut r = meshopt::simplify_with_attributes_and_locks(&idx, &data, &attrs, &weights, 24, &lock, target, max_error, opts, None);
            if aggressive && r.len() > target * 2 {
                let s = meshopt::simplify_sloppy(&idx, &data, target, max_error, None);
                if !s.is_empty() {
                    r = s;
                }
            }
            out.tri_mat.extend(std::iter::repeat_n(m, r.len() / 3));
            out.idx.extend(r);
        }
        out.compact();
        out
    }

    /// Reorders for GPU vertex cache, overdraw and fetch efficiency. Shape is unchanged.
    pub fn optimize(&mut self) {
        if self.is_empty() {
            return;
        }
        let data = VertexDataAdapter::new(meshopt::typed_to_bytes(&self.pos), 12, 0).expect("tightly packed positions");
        let mut idx = Vec::with_capacity(self.idx.len());
        let mut mats = Vec::with_capacity(self.tri_mat.len());
        for m in 0..self.mats.len() as u16 {
            let part: Vec<u32> = self.idx.chunks_exact(3).zip(&self.tri_mat).filter(|(_, x)| **x == m).flat_map(|(t, _)| t.iter().copied()).collect();
            if part.is_empty() {
                continue;
            }
            let mut part = meshopt::optimize_vertex_cache(&part, self.pos.len());
            meshopt::optimize_overdraw_in_place(&mut part, &data, 1.05);
            mats.extend(std::iter::repeat_n(m, part.len() / 3));
            idx.extend(part);
        }
        self.idx = idx;
        self.tri_mat = mats;
        // Fetch order: first use wins.
        self.compact();
    }
}
