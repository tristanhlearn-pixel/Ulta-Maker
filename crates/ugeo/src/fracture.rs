use crate::{Geo, noise, prims};
use glam::*;
use rayon::prelude::*;
use std::collections::HashMap;

/// Keeps the part of `g` where `n·p <= d`, closing the cut with material `cap`.
pub fn clip(g: &Geo, n: Vec3, d: f32, cap: &str) -> Geo {
    let n = n.normalize_or(Vec3::Y);
    let eps = g.default_eps();
    let side: Vec<f32> = g.pos.iter().map(|p| { let s = n.dot(*p) - d; if s.abs() < eps { 0.0 } else { s } }).collect();
    if side.iter().all(|s| *s <= 0.0) {
        return g.clone();
    }
    let mut out = g.clone();
    out.idx.clear();
    out.tri_mat.clear();
    let mut cut: HashMap<(u32, u32), u32> = HashMap::new();
    for (t, tri) in g.idx.chunks_exact(3).enumerate() {
        let s = [0, 1, 2].map(|k| side[tri[k] as usize]);
        if s.iter().all(|x| *x >= 0.0) {
            continue;
        }
        let mut keep = Vec::with_capacity(4);
        for k in 0..3 {
            let j = (k + 1) % 3;
            if s[k] <= 0.0 {
                keep.push(tri[k]);
            }
            if s[k] * s[j] < 0.0 {
                let (a, b) = (tri[k], tri[j]);
                keep.push(*cut.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    // Interpolate in an order fixed by position, so vertices split for shading still
                    // produce bit-identical cut points.
                    let (pa, pb) = (g.pos[a as usize].to_array(), g.pos[b as usize].to_array());
                    let (a, b) = if pa.partial_cmp(&pb) == Some(std::cmp::Ordering::Less) { (a, b) } else { (b, a) };
                    let (sa, sb) = (side[a as usize], side[b as usize]);
                    out.lerp_vertex(a as usize, b as usize, sa / (sa - sb))
                }));
            }
        }
        for k in 1..keep.len().saturating_sub(1) {
            out.idx.extend([keep[0], keep[k], keep[k + 1]]);
            out.tri_mat.push(g.tri_mat[t]);
        }
    }
    // Whatever is now open along the plane is the outline of the cut.
    let weld = out.weld_map(eps * 2.0);
    for i in 0..out.pos.len() {
        out.pos[i] = out.pos[weld[i] as usize];
    }
    let on: Vec<bool> = out.pos.iter().map(|p| (n.dot(*p) - d).abs() < eps * 4.0).collect();
    let mut edges: HashMap<(u32, u32), (i32, (u32, u32))> = HashMap::new();
    for tri in out.idx.chunks_exact(3) {
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            let (wa, wb) = (weld[a as usize], weld[b as usize]);
            if on[a as usize] && on[b as usize] && wa != wb {
                let e = edges.entry((wa.min(wb), wa.max(wb))).or_insert((0, (wa, wb)));
                e.0 += if wa < wb { 1 } else { -1 };
                e.1 = (wa, wb);
            }
        }
    }
    let mut open: Vec<(u32, u32)> = edges.into_values().filter(|e| e.0 != 0).map(|e| e.1).collect();
    open.sort_unstable();
    let segs = open.into_iter().map(|(a, b)| (out.pos[b as usize], out.pos[a as usize])).collect();
    let m = out.material_slot(cap);
    add_caps(&mut out, segs, n, m, eps);
    out.compact();
    out
}

fn add_caps(out: &mut Geo, segs: Vec<(Vec3, Vec3)>, n: Vec3, mat: u16, eps: f32) {
    if segs.is_empty() {
        return;
    }
    let pts: Vec<Vec3> = segs.iter().flat_map(|s| [s.0, s.1]).collect();
    let weld = Geo { pos: pts.clone(), ..Default::default() }.weld_map(eps * 2.0);
    let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
    for i in 0..segs.len() {
        let (a, b) = (weld[i * 2], weld[i * 2 + 1]);
        if a != b {
            next.entry(a).or_default().push(b);
        }
    }
    let u = n.any_orthonormal_vector();
    let v = n.cross(u);
    let flat = |i: u32| vec2(pts[i as usize].dot(u), pts[i as usize].dot(v));
    let mut starts: Vec<u32> = next.keys().copied().collect();
    starts.sort_unstable();
    let mut loops: Vec<Vec<u32>> = Vec::new();
    for s in starts {
        while next.get(&s).is_some_and(|l| !l.is_empty()) {
            let mut l = vec![s];
            let mut cur = s;
            while let Some(nx) = next.get_mut(&cur).and_then(|l| l.pop()) {
                if nx == s {
                    break;
                }
                l.push(nx);
                cur = nx;
                if l.len() > pts.len() {
                    break;
                }
            }
            if l.len() >= 3 {
                loops.push(l);
            }
        }
    }
    let polys: Vec<Vec<Vec2>> = loops.iter().map(|l| l.iter().map(|i| flat(*i)).collect()).collect();
    let inside = |p: Vec2, poly: &[Vec2]| {
        let mut c = false;
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                c = !c;
            }
        }
        c
    };
    // Even nesting depth is solid, odd is a hole of the smallest loop around it.
    let depth: Vec<usize> = (0..polys.len()).map(|i| (0..polys.len()).filter(|j| *j != i && inside(polys[i][0], &polys[*j])).count()).collect();
    for i in 0..polys.len() {
        if depth[i] % 2 == 1 {
            continue;
        }
        let holes: Vec<usize> = (0..polys.len()).filter(|j| depth[*j] == depth[i] + 1 && inside(polys[*j][0], &polys[i])).collect();
        let tris = prims::triangulate(&polys[i], &holes.iter().map(|h| polys[*h].clone()).collect::<Vec<_>>());
        let ids: Vec<u32> = loops[i].iter().chain(holes.iter().flat_map(|h| &loops[*h])).copied().collect();
        let base = out.pos.len() as u32;
        for id in ids {
            out.push_vertex(pts[id as usize], n, flat(id));
            if out.is_skinned() || !out.joints.is_empty() {
                out.joints.push([0; 4]);
                out.weights.push(Vec4::X);
            }
        }
        // Every outline edge must appear exactly once or the cut would leak.
        let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
        for t in tris.chunks_exact(3) {
            for k in 0..3 {
                *edges.entry((t[k], t[(k + 1) % 3])).or_default() += 1;
            }
        }
        let n0 = loops[i].len() as u32;
        let ccw = prims::signed_area(&polys[i]) > 0.0;
        let sealed = (0..n0).all(|k| { let (a, b) = (k, (k + 1) % n0); edges.get(&if ccw { (a, b) } else { (b, a) }) == Some(&1) });
        if sealed || !holes.is_empty() {
            for t in tris.chunks_exact(3) {
                out.idx.extend(t.iter().map(|x| x + base));
                out.tri_mat.push(mat);
            }
        } else {
            let mid = loops[i].iter().map(|k| pts[*k as usize]).sum::<Vec3>() / n0 as f32;
            let c = out.push_vertex(mid, n, vec2(mid.dot(u), mid.dot(v)));
            if !out.joints.is_empty() {
                out.joints.push([0; 4]);
                out.weights.push(Vec4::X);
            }
            for k in 0..n0 {
                let (a, b) = (base + k, base + (k + 1) % n0);
                out.idx.extend(if ccw { [a, b, c] } else { [b, a, c] });
                out.tri_mat.push(mat);
            }
        }
    }
}

/// Breaks a solid into convex-cut chunks around random cell centres. `focus` clusters the pieces
/// around a point, such as a bullet impact. Interior faces use the `inner` material.
pub fn voronoi(g: &Geo, pieces: usize, seed: u64, inner: &str, focus: Option<Vec3>) -> Vec<Geo> {
    let (lo, hi) = g.bounds();
    let bvh = crate::Bvh::new(g);
    let mut rng = noise::Rng::new(seed);
    let mut sites: Vec<Vec3> = Vec::new();
    let mut tries = 0;
    while sites.len() < pieces.max(1) && tries < pieces * 60 + 100 {
        tries += 1;
        let mut p = lo + (hi - lo) * vec3(rng.f32(), rng.f32(), rng.f32());
        if let Some(f) = focus {
            p = f + (p - f) * rng.f32().powf(1.2);
        }
        if bvh.inside(p) {
            sites.push(p);
        }
    }
    if sites.len() < 2 {
        return vec![g.clone()];
    }
    (0..sites.len())
        .into_par_iter()
        .flat_map_iter(|i| {
            let mut order: Vec<usize> = (0..sites.len()).filter(|j| *j != i).collect();
            order.sort_by(|a, b| sites[*a].distance_squared(sites[i]).total_cmp(&sites[*b].distance_squared(sites[i])));
            let mut c = g.clone();
            for j in order {
                let (lo, hi) = c.bounds();
                let reach = (lo - sites[i]).abs().max((hi - sites[i]).abs()).length();
                let gap = sites[j].distance(sites[i]);
                if gap * 0.5 > reach {
                    break;
                }
                let n = (sites[j] - sites[i]) / gap.max(1e-9);
                c = clip(&c, n, n.dot((sites[i] + sites[j]) * 0.5), inner);
                if c.is_empty() {
                    break;
                }
            }
            c.split_loose().into_iter().filter(|c| c.tri_count() >= 4).collect::<Vec<_>>()
        })
        .collect()
}
