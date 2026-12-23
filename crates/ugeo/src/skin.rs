use crate::Geo;
use glam::*;
use rayon::prelude::*;

/// A bone segment in model space used for automatic weighting.
#[derive(Clone, Debug)]
pub struct BoneSeg {
    pub name: String,
    pub a: Vec3,
    pub b: Vec3,
    /// Thickness of the body part around the bone, in metres.
    pub radius: f32,
}

/// Keeps the four strongest influences and normalises them.
pub fn top4(mut w: Vec<(u16, f32)>) -> ([u16; 4], Vec4) {
    w.retain(|e| e.1 > 1e-4);
    w.sort_by(|a, b| b.1.total_cmp(&a.1));
    w.truncate(4);
    let sum: f32 = w.iter().map(|e| e.1).sum();
    if sum <= 0.0 {
        return ([0; 4], Vec4::X);
    }
    let (mut j, mut x) = ([0; 4], Vec4::ZERO);
    for (i, (b, v)) in w.iter().enumerate() {
        j[i] = *b;
        x[i] = v / sum;
    }
    (j, x)
}

/// `armL` ⇄ `armR`, `arm_left` ⇄ `arm_right`, `L_arm` ⇄ `R_arm`.
pub fn mirror_name(n: &str) -> String {
    for (a, b) in [("left", "right"), ("Left", "Right"), ("_l", "_r"), (".L", ".R"), (".l", ".r")] {
        if let Some(s) = n.strip_suffix(a) {
            return format!("{s}{b}");
        }
        if let Some(s) = n.strip_suffix(b) {
            return format!("{s}{a}");
        }
    }
    for (a, b) in [("L_", "R_"), ("l_", "r_")] {
        if let Some(s) = n.strip_prefix(a) {
            return format!("{b}{s}");
        }
        if let Some(s) = n.strip_prefix(b) {
            return format!("{a}{s}");
        }
    }
    if let Some(s) = n.strip_suffix('L') {
        return format!("{s}R");
    }
    if let Some(s) = n.strip_suffix('R') {
        return format!("{s}L");
    }
    n.to_string()
}

impl Geo {
    /// Attaches every vertex rigidly to one bone.
    pub fn bind_bone(&mut self, bone: &str) {
        self.bones = vec![bone.to_string()];
        self.joints = vec![[0; 4]; self.pos.len()];
        self.weights = vec![Vec4::X; self.pos.len()];
    }

    /// Automatic skinning: weights fall off with distance from each bone relative to its radius, then
    /// diffuse over the surface so joints bend smoothly.
    pub fn bind_auto(&mut self, bones: &[BoneSeg], sharpness: f32, smoothing: u32) {
        if bones.is_empty() {
            return;
        }
        let weld = self.weld_map(self.default_eps());
        let raw: Vec<Vec<(u16, f32)>> = (0..self.pos.len())
            .into_par_iter()
            .map(|i| {
                if weld[i] as usize != i {
                    return Vec::new();
                }
                let p = self.pos[i];
                let d: Vec<f32> = bones
                    .iter()
                    .map(|b| {
                        let ab = b.b - b.a;
                        let t = if ab.length_squared() > 1e-12 { ((p - b.a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
                        p.distance(b.a + ab * t) / b.radius.max(1e-4)
                    })
                    .collect();
                let near = d.iter().copied().fold(f32::INFINITY, f32::min).max(1e-3);
                let w = d.iter().enumerate().map(|(k, x)| (k as u16, (near / x.max(1e-3)).powf(sharpness.max(1.0)))).collect();
                let (j, x) = top4(w);
                (0..4).filter(|k| x[*k] > 0.0).map(|k| (j[k], x[k])).collect()
            })
            .collect();
        let mut adj: Vec<Vec<u32>> = vec![Vec::new(); self.pos.len()];
        for t in self.idx.chunks_exact(3) {
            let v = [weld[t[0] as usize], weld[t[1] as usize], weld[t[2] as usize]];
            for k in 0..3 {
                let (a, b) = (v[k], v[(k + 1) % 3]);
                if a != b {
                    if !adj[a as usize].contains(&b) {
                        adj[a as usize].push(b);
                    }
                    if !adj[b as usize].contains(&a) {
                        adj[b as usize].push(a);
                    }
                }
            }
        }
        let mut cur = raw;
        for _ in 0..smoothing {
            cur = (0..cur.len())
                .into_par_iter()
                .map(|i| {
                    if cur[i].is_empty() {
                        return Vec::new();
                    }
                    let mut acc: Vec<(u16, f32)> = cur[i].iter().map(|e| (e.0, e.1 * 0.5)).collect();
                    let k = 0.5 / adj[i].len().max(1) as f32;
                    for n in &adj[i] {
                        for (j, w) in &cur[*n as usize] {
                            match acc.iter_mut().find(|e| e.0 == *j) {
                                Some(e) => e.1 += w * k,
                                None => acc.push((*j, w * k)),
                            }
                        }
                    }
                    let (j, x) = top4(acc);
                    (0..4).filter(|k| x[*k] > 0.0).map(|k| (j[k], x[k])).collect()
                })
                .collect();
        }
        self.bones = bones.iter().map(|b| b.name.clone()).collect();
        self.joints = Vec::with_capacity(self.pos.len());
        self.weights = Vec::with_capacity(self.pos.len());
        for w in &weld {
            let (j, x) = top4(cur[*w as usize].clone());
            self.joints.push(j);
            self.weights.push(x);
        }
    }
}
