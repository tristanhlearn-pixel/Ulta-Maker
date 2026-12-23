use crate::Geo;
use glam::*;

/// Projects UVs from the dominant axis of each triangle, in metres divided by `size`.
/// Vertices shared by differently facing triangles are split.
pub fn box_project(g: &mut Geo, size: f32) {
    let s = 1.0 / size.max(1e-6);
    planar_by(g, |n, p| {
        let a = n.abs();
        (if a.y >= a.x && a.y >= a.z {
            (0 + (n.y < 0.0) as u8, vec2(p.x, if n.y >= 0.0 { p.z } else { -p.z }))
        } else if a.x >= a.z {
            (2 + (n.x < 0.0) as u8, vec2(if n.x >= 0.0 { -p.z } else { p.z }, -p.y))
        } else {
            (4 + (n.z < 0.0) as u8, vec2(if n.z >= 0.0 { p.x } else { -p.x }, -p.y))
        }, s)
    });
}

fn planar_by(g: &mut Geo, f: impl Fn(Vec3, Vec3) -> ((u8, Vec2), f32)) {
    let src = g.clone();
    let mut map = std::collections::HashMap::new();
    let mut order = Vec::new();
    let mut uvs = Vec::new();
    for t in 0..src.tri_count() {
        let [a, b, c] = src.tri(t);
        let n = (b - a).cross(c - a).normalize_or_zero();
        for k in 0..3 {
            let v = src.idx[t * 3 + k];
            let ((side, uv), s) = f(n, src.pos[v as usize]);
            let id = *map.entry((v, side)).or_insert_with(|| {
                order.push(v as usize);
                uvs.push(uv * s);
                order.len() as u32 - 1
            });
            g.idx[t * 3 + k] = id;
        }
    }
    g.pick_vertices(&order);
    g.uv = uvs;
}

/// Flat projection along `axis`.
pub fn planar(g: &mut Geo, axis: Vec3, size: f32) {
    let n = axis.normalize_or(Vec3::Y);
    let u = if n.y.abs() > 0.99 { Vec3::X } else { Vec3::Y.cross(n).normalize() };
    let v = u.cross(n);
    for (uv, p) in g.uv.iter_mut().zip(&g.pos) {
        *uv = vec2(p.dot(u), p.dot(v)) / size.max(1e-6);
    }
}

/// Wraps around the Y axis: u = angle (0..1), v = height in metres divided by `size`.
pub fn cylindrical(g: &mut Geo, size: f32) {
    seam_wrap(g, |p| vec2(p.x.atan2(p.z) / std::f32::consts::TAU + 0.5, -p.y / size.max(1e-6)));
}

/// Equirectangular mapping, 0..1.
pub fn spherical(g: &mut Geo) {
    seam_wrap(g, |p| {
        let d = p.normalize_or(Vec3::Y);
        vec2(d.x.atan2(d.z) / std::f32::consts::TAU + 0.5, d.y.clamp(-1.0, 1.0).acos() / std::f32::consts::PI)
    });
}

fn seam_wrap(g: &mut Geo, f: impl Fn(Vec3) -> Vec2) {
    let src = g.clone();
    g.uv = src.pos.iter().map(|p| f(*p)).collect();
    let mut order: Vec<usize> = (0..src.pos.len()).collect();
    let mut extra = std::collections::HashMap::new();
    let mut uvs = g.uv.clone();
    for t in 0..src.tri_count() {
        let v = [0, 1, 2].map(|k| src.idx[t * 3 + k] as usize);
        let hi = v.iter().map(|i| g.uv[*i].x).fold(f32::MIN, f32::max);
        for (k, &i) in v.iter().enumerate() {
            if hi - g.uv[i].x > 0.5 {
                let id = *extra.entry(i).or_insert_with(|| {
                    order.push(i);
                    uvs.push(g.uv[i] + Vec2::X);
                    order.len() as u32 - 1
                });
                g.idx[t * 3 + k] = id;
            }
        }
    }
    g.pick_vertices(&order);
    g.uv = uvs;
}

pub fn transform(g: &mut Geo, scale: Vec2, offset: Vec2, rot_deg: f32) {
    let r = Vec2::from_angle(rot_deg.to_radians());
    g.uv.iter_mut().for_each(|u| *u = r.rotate(*u * scale) + offset);
}

/// Rescales so the UVs exactly fill 0..1.
pub fn fit(g: &mut Geo) {
    let (lo, hi) = g.uv.iter().fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(a, b), u| (a.min(*u), b.max(*u)));
    let d = (hi - lo).max(Vec2::splat(1e-9));
    g.uv.iter_mut().for_each(|u| *u = (*u - lo) / d);
}

/// Automatic unwrap into a single 0..1 atlas with no overlaps: grows charts over similarly facing
/// triangles, projects each one flat and shelf-packs them. For unique painting and lightmaps.
pub fn unwrap(g: &mut Geo, max_angle: f32, padding: f32) {
    let src = g.clone();
    let tris = src.tri_count();
    if tris == 0 {
        return;
    }
    let weld = src.weld_map(src.default_eps());
    let normal = |t: usize| {
        let [a, b, c] = src.tri(t);
        (b - a).cross(c - a)
    };
    let mut edges: std::collections::HashMap<(u32, u32), Vec<u32>> = Default::default();
    for t in 0..tris {
        for k in 0..3 {
            let (a, b) = (weld[src.idx[t * 3 + k] as usize], weld[src.idx[t * 3 + (k + 1) % 3] as usize]);
            edges.entry((a.min(b), a.max(b))).or_default().push(t as u32);
        }
    }
    let mut order: Vec<usize> = (0..tris).collect();
    order.sort_by(|a, b| normal(*b).length_squared().total_cmp(&normal(*a).length_squared()));
    let limit = max_angle.to_radians().cos();
    let mut chart = vec![u32::MAX; tris];
    let mut charts: Vec<(Vec<usize>, Vec3)> = Vec::new();
    for seed in order {
        if chart[seed] != u32::MAX {
            continue;
        }
        let id = charts.len() as u32;
        let axis = normal(seed).normalize_or(Vec3::Y);
        let mut list = vec![seed];
        chart[seed] = id;
        let mut i = 0;
        while i < list.len() {
            let t = list[i];
            i += 1;
            for k in 0..3 {
                let (a, b) = (weld[src.idx[t * 3 + k] as usize], weld[src.idx[t * 3 + (k + 1) % 3] as usize]);
                for &o in &edges[&(a.min(b), a.max(b))] {
                    if chart[o as usize] == u32::MAX && normal(o as usize).normalize_or_zero().dot(axis) > limit {
                        chart[o as usize] = id;
                        list.push(o as usize);
                    }
                }
            }
        }
        charts.push((list, axis));
    }
    // Project each chart, rotating it to its tightest axis-aligned box.
    struct Island {
        tris: Vec<usize>,
        uv: Vec<[Vec2; 3]>,
        size: Vec2,
    }
    let mut islands: Vec<Island> = charts
        .into_iter()
        .map(|(tris, axis)| {
            let (u, v) = axis.any_orthonormal_pair();
            let flat: Vec<[Vec2; 3]> = tris.iter().map(|t| src.tri(*t).map(|p| vec2(p.dot(u), p.dot(v)))).collect();
            let mut best = (f32::INFINITY, Vec2::X, Vec2::ZERO, Vec2::ZERO);
            for k in 0..18 {
                let r = Vec2::from_angle(k as f32 * 5f32.to_radians());
                let (lo, hi) = flat.iter().flatten().fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(a, b), p| { let q = r.rotate(*p); (a.min(q), b.max(q)) });
                let d = hi - lo;
                if d.x * d.y < best.0 {
                    best = (d.x * d.y, r, lo, d);
                }
            }
            let (_, r, lo, mut size) = best;
            let mut uv: Vec<[Vec2; 3]> = flat.iter().map(|t| t.map(|p| r.rotate(p) - lo)).collect();
            if size.y > size.x {
                uv.iter_mut().flatten().for_each(|p| *p = vec2(p.y, size.x - p.x));
                size = size.yx();
            }
            Island { tris, uv, size }
        })
        .collect();
    islands.sort_by(|a, b| b.size.y.total_cmp(&a.size.y));
    let total: f32 = islands.iter().map(|i| i.size.x * i.size.y).sum();
    let pad = padding * total.sqrt();
    let widest = islands.iter().map(|i| i.size.x).fold(0.0, f32::max) + 2.0 * pad;
    let mut side = (total.sqrt() * 1.05).max(widest);
    let places = loop {
        let (mut x, mut y, mut row) = (pad, pad, 0.0f32);
        let mut places = Vec::with_capacity(islands.len());
        for i in &islands {
            if x + i.size.x + pad > side {
                x = pad;
                y += row + pad;
                row = 0.0;
            }
            places.push(vec2(x, y));
            x += i.size.x + pad;
            row = row.max(i.size.y);
        }
        if y + row + pad <= side {
            break places;
        }
        side *= 1.05;
    };
    let mut map = std::collections::HashMap::new();
    let (mut pick, mut uvs) = (Vec::new(), Vec::new());
    for (ii, i) in islands.iter().enumerate() {
        for (t, uv) in i.tris.iter().zip(&i.uv) {
            for k in 0..3 {
                let v = src.idx[t * 3 + k];
                let id = *map.entry((v, ii)).or_insert_with(|| {
                    pick.push(v as usize);
                    uvs.push((uv[k] + places[ii]) / side);
                    pick.len() as u32 - 1
                });
                g.idx[t * 3 + k] = id;
            }
        }
    }
    g.pick_vertices(&pick);
    g.uv = uvs;
}
