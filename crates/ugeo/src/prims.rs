use crate::Geo;
use glam::*;
use std::f32::consts::{PI, TAU};

fn done(mut g: Geo, mats: bool) -> Geo {
    g.fill_attributes();
    if mats && g.mats.is_empty() {
        g.mats.push(String::new());
    }
    g
}

/// Triangulates a polygon with holes. Returns indices into `outline` followed by each hole's points.
pub fn triangulate(outline: &[Vec2], holes: &[Vec<Vec2>]) -> Vec<u32> {
    let mut pts: Vec<[f64; 2]> = outline.iter().map(|p| p.as_dvec2().to_array()).collect();
    let mut starts = Vec::new();
    for h in holes {
        starts.push(pts.len() as u32);
        pts.extend(h.iter().map(|p| p.as_dvec2().to_array()));
    }
    let mut out: Vec<u32> = Vec::new();
    earcut::Earcut::new().earcut(pts.iter().copied(), &starts, &mut out);
    // Normalise winding to counter-clockwise.
    for t in out.chunks_exact_mut(3) {
        let [a, b, c] = [0, 1, 2].map(|k| DVec2::from(pts[t[k] as usize]));
        if (b - a).perp_dot(c - a) < 0.0 {
            t.swap(1, 2);
        }
    }
    restore_collinear(&mut out, pts.len(), outline.len(), &starts);
    out
}

/// Earcut discards points lying on straight edges. Neighbouring geometry still uses them, so they
/// are stitched back in to keep the result crack-free.
fn restore_collinear(out: &mut Vec<u32>, total: usize, outer: usize, starts: &[u32]) {
    let mut used = vec![false; total];
    out.iter().for_each(|i| used[*i as usize] = true);
    if used.iter().all(|u| *u) || out.is_empty() {
        return;
    }
    let mut ranges = vec![0..outer];
    for (i, s) in starts.iter().enumerate() {
        ranges.push(*s as usize..starts.get(i + 1).map_or(total, |e| *e as usize));
    }
    for r in ranges {
        let n = r.len();
        let Some(first) = r.clone().find(|i| used[*i]) else { continue };
        let at = |k: usize| (r.start + (first - r.start + k) % n) as u32;
        let mut k = 0;
        while k < n {
            let mut j = k + 1;
            while j < n && !used[at(j) as usize] {
                j += 1;
            }
            if j > k + 1 {
                let (a, b) = (at(k), at(j));
                let run: Vec<u32> = (k..=j).map(at).collect();
                let edge = (0..out.len()).find(|&c| { let t = c / 3 * 3; let (x, y) = (out[c], out[t + (c + 1 - t) % 3]); (x, y) == (a, b) || (x, y) == (b, a) });
                if let Some(c) = edge {
                    let t = c / 3 * 3;
                    let forward = out[c] == a;
                    let apex = out[t + (c + 2 - t) % 3];
                    out.drain(t..t + 3);
                    for w in run.windows(2) {
                        out.extend(if forward { [w[0], w[1], apex] } else { [w[1], w[0], apex] });
                    }
                }
            }
            k = j;
        }
    }
}

pub fn signed_area(p: &[Vec2]) -> f32 {
    (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>() * 0.5
}

/// Horizontal grid facing +Y.
pub fn plane(w: f32, d: f32, sx: u32, sz: u32) -> Geo {
    let (sx, sz) = (sx.max(1), sz.max(1));
    let mut g = Geo::new();
    for j in 0..=sz {
        for i in 0..=sx {
            let (u, v) = (i as f32 / sx as f32, j as f32 / sz as f32);
            g.push_vertex(vec3((u - 0.5) * w, 0.0, (v - 0.5) * d), Vec3::Y, vec2(u * w, v * d));
        }
    }
    let row = sx + 1;
    for j in 0..sz {
        for i in 0..sx {
            let a = j * row + i;
            g.push_quad(a, a + row, a + row + 1, a + 1);
        }
    }
    done(g, true)
}

/// Box centred at the origin. `bevel` rounds every edge with `bevel_segs` steps; `segs` subdivides
/// the flat faces so the box can be deformed.
pub fn cuboid(size: Vec3, bevel: f32, bevel_segs: u32, segs: UVec3) -> Geo {
    let half = size * 0.5;
    let bevel = bevel.clamp(0.0, half.min_element());
    let mut g = Geo::new();
    // Coordinates along one axis: bevel steps, flat segments, bevel steps. `(core, offset)` where
    // offset in [-1, 1] is the position on the rounded corner.
    let axis = |h: f32, seg: u32| -> Vec<(f32, f32)> {
        let core = h - bevel;
        let seg = seg.max(1);
        let mut v = Vec::new();
        if bevel > 0.0 {
            let bs = bevel_segs.max(1);
            for i in 0..bs {
                v.push((-core, -1.0 + i as f32 / bs as f32));
            }
        }
        for i in 0..=seg {
            v.push((-core + 2.0 * core * i as f32 / seg as f32, 0.0));
        }
        if bevel > 0.0 {
            let bs = bevel_segs.max(1);
            for i in 1..=bs {
                v.push((core, i as f32 / bs as f32));
            }
        }
        v
    };
    // Right-handed face frames: u × v = n.
    let faces = [(Vec3::X, Vec3::NEG_Z, Vec3::Y), (Vec3::NEG_X, Vec3::Z, Vec3::Y), (Vec3::Y, Vec3::X, Vec3::NEG_Z), (Vec3::NEG_Y, Vec3::X, Vec3::Z), (Vec3::Z, Vec3::X, Vec3::Y), (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y)];
    let pick = |v: Vec3, s: Vec3| v.abs().dot(s);
    for (n, u, v) in faces {
        let (hu, hv, hn) = (pick(u, half), pick(v, half), pick(n, half));
        let su = pick(u, segs.as_vec3()) as u32;
        let sv = pick(v, segs.as_vec3()) as u32;
        let (au, av) = (axis(hu, su), axis(hv, sv));
        let base = g.pos.len() as u32;
        for (cv, ov) in &av {
            for (cu, ou) in &au {
                // The outer half of each bevel belongs to the neighbouring face, so map the patch to
                // 45 degrees each way: offsets are tangents of the angle.
                let (tu, tv) = ((ou * PI / 4.0).tan(), (ov * PI / 4.0).tan());
                let dir = (n + u * tu + v * tv).normalize();
                let core = u * *cu + v * *cv + n * (hn - bevel);
                let p = core + dir * bevel;
                g.push_vertex(p, dir, vec2(p.dot(u) + hu, hv - p.dot(v)));
            }
        }
        let row = au.len() as u32;
        for j in 0..av.len() as u32 - 1 {
            for i in 0..row - 1 {
                let a = base + j * row + i;
                g.push_quad(a, a + 1, a + row + 1, a + row);
            }
        }
    }
    let mut g = done(g, true);
    g.compact();
    g
}

/// Surface of revolution around Y. `profile` is `(radius, y)` from bottom to top.
/// Points sharing a position create a hard edge; `smooth_angle` controls the rest.
pub fn lathe(profile: &[Vec2], segs: u32, arc_deg: f32, smooth_angle: f32) -> Geo {
    let segs = segs.max(3);
    let mut g = Geo::new();
    if profile.len() < 2 {
        return done(g, true);
    }
    let arc = arc_deg.clamp(0.1, 360.0).to_radians();
    let max_r = profile.iter().fold(0.0f32, |m, p| m.max(p.x));
    let mut len = vec![0.0];
    for w in profile.windows(2) {
        len.push(len.last().unwrap() + w[0].distance(w[1]));
    }
    for s in 0..=segs {
        let t = s as f32 / segs as f32;
        let (sin, cos) = (t * arc).sin_cos();
        for (i, p) in profile.iter().enumerate() {
            let r = p.x.max(0.0);
            g.push_vertex(vec3(r * sin, p.y, r * cos), Vec3::Y, vec2(t * arc * max_r, -len[i]));
        }
    }
    let n = profile.len() as u32;
    for s in 0..segs {
        for i in 0..n - 1 {
            let a = s * n + i;
            let b = a + n;
            if profile[i as usize].distance_squared(profile[i as usize + 1]) < 1e-14 {
                continue;
            }
            g.push_quad(a, b, b + 1, a + 1);
        }
    }
    let mut g = done(g, true);
    g.compact();
    g.compute_normals(smooth_angle);
    g
}

/// Cylinder, cone or tapered tube section centred at the origin, capped, with optional rounded rims.
pub fn cylinder(r_bottom: f32, r_top: f32, h: f32, segs: u32, hsegs: u32, bevel: f32) -> Geo {
    let y = h * 0.5;
    let b = bevel.clamp(0.0, (h * 0.5).min(r_bottom.max(r_top)));
    let mut p = vec![vec2(0.0, -y)];
    let rim = |p: &mut Vec<Vec2>, r: f32, y: f32, up: bool| {
        let b = b.min(r);
        if b > 0.0 && r > 0.0 {
            for i in 0..=4 {
                let a = i as f32 / 4.0 * PI / 2.0;
                let (s, c) = a.sin_cos();
                p.push(if up { vec2(r - b + b * c, y - b + b * s) } else { vec2(r - b + b * s, y + b - b * c) });
            }
        } else {
            p.push(vec2(r, y));
        }
    };
    rim(&mut p, r_bottom, -y, false);
    let (start, end_r) = (*p.last().unwrap(), r_top);
    let end = vec2(end_r, y - b.min(end_r));
    for i in 1..hsegs.max(1) {
        p.push(start.lerp(end, i as f32 / hsegs as f32));
    }
    rim(&mut p, r_top, y, true);
    p.push(vec2(0.0, y));
    lathe(&p, segs, 360.0, 35.0)
}

pub fn sphere(r: f32, segs: u32, rings: u32) -> Geo {
    let (segs, rings) = (segs.max(3), rings.max(2));
    let mut g = Geo::new();
    for j in 0..=rings {
        let v = j as f32 / rings as f32;
        let (sp, cp) = (v * PI).sin_cos();
        for i in 0..=segs {
            let u = i as f32 / segs as f32;
            let (st, ct) = (u * TAU).sin_cos();
            let n = vec3(sp * st, cp, sp * ct);
            g.push_vertex(n * r, n, vec2(u * TAU * r, v * PI * r));
        }
    }
    let row = segs + 1;
    for j in 0..rings {
        for i in 0..segs {
            let a = j * row + i;
            g.push_quad(a, a + row, a + row + 1, a + 1);
        }
    }
    let mut g = done(g, true);
    g.compact();
    g
}

/// Evenly triangulated sphere, the better base for sculpting and rocks.
pub fn icosphere(r: f32, levels: u32) -> Geo {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let mut v: Vec<Vec3> = [(-1., t, 0.), (1., t, 0.), (-1., -t, 0.), (1., -t, 0.), (0., -1., t), (0., 1., t), (0., -1., -t), (0., 1., -t), (t, 0., -1.), (t, 0., 1.), (-t, 0., -1.), (-t, 0., 1.)].iter().map(|p| vec3(p.0, p.1, p.2).normalize()).collect();
    let mut f: Vec<[u32; 3]> = vec![[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]];
    for _ in 0..levels.min(8) {
        let mut mid = std::collections::HashMap::new();
        let mut next = Vec::with_capacity(f.len() * 4);
        for [a, b, c] in f {
            let mut m = |i: u32, j: u32| {
                *mid.entry((i.min(j), i.max(j))).or_insert_with(|| {
                    v.push((v[i as usize] + v[j as usize]).normalize());
                    v.len() as u32 - 1
                })
            };
            let (ab, bc, ca) = (m(a, b), m(b, c), m(c, a));
            next.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        f = next;
    }
    let mut g = Geo::new();
    for n in v {
        let uv = vec2(n.x.atan2(n.z) * r, n.y.acos() * r);
        g.push_vertex(n * r, n, uv);
    }
    for [a, b, c] in f {
        g.push_tri(a, b, c);
    }
    done(g, true)
}

/// Capsule along Y; `h` is the length of the straight middle.
pub fn capsule(r: f32, h: f32, segs: u32, rings: u32) -> Geo {
    let rings = rings.max(2);
    let mut p = Vec::new();
    for i in 0..=rings {
        let a = -PI / 2.0 + i as f32 / rings as f32 * PI / 2.0;
        p.push(vec2(r * a.cos(), -h * 0.5 + r * a.sin()));
    }
    for i in 0..=rings {
        let a = i as f32 / rings as f32 * PI / 2.0;
        p.push(vec2(r * a.cos(), h * 0.5 + r * a.sin()));
    }
    lathe(&p, segs, 360.0, 180.0)
}

/// Ring in the XZ plane.
pub fn torus(r: f32, tube: f32, segs: u32, sides: u32) -> Geo {
    let (segs, sides) = (segs.max(3), sides.max(3));
    let mut g = Geo::new();
    for i in 0..=segs {
        let u = i as f32 / segs as f32;
        let (s, c) = (u * TAU).sin_cos();
        let out = vec3(s, 0.0, c);
        for j in 0..=sides {
            let v = j as f32 / sides as f32;
            let (sv, cv) = (v * TAU).sin_cos();
            let n = out * cv + Vec3::Y * sv;
            g.push_vertex(out * r + n * tube, n, vec2(u * TAU * r, v * TAU * tube));
        }
    }
    let row = sides + 1;
    for i in 0..segs {
        for j in 0..sides {
            let a = i * row + j;
            g.push_quad(a, a + row, a + row + 1, a + 1);
        }
    }
    done(g, true)
}

/// Extrudes a 2D outline (XY plane) along Z, centred, with bevelled front and back edges.
pub fn extrude(outline: &[Vec2], holes: &[Vec<Vec2>], depth: f32, bevel: f32, bevel_segs: u32, segs: u32) -> Geo {
    if outline.len() < 3 {
        return done(Geo::new(), true);
    }
    let mut outer = outline.to_vec();
    if signed_area(&outer) < 0.0 {
        outer.reverse();
    }
    let holes: Vec<Vec<Vec2>> = holes
        .iter()
        .filter(|h| h.len() >= 3)
        .map(|h| {
            let mut h = h.clone();
            if signed_area(&h) > 0.0 {
                h.reverse();
            }
            h
        })
        .collect();
    let hz = depth * 0.5;
    let bevel = bevel.clamp(0.0, hz);
    let inset = |loop_: &[Vec2], amount: f32| -> Vec<Vec2> {
        let n = loop_.len();
        (0..n)
            .map(|i| {
                let (a, p, b) = (loop_[(i + n - 1) % n], loop_[i], loop_[(i + 1) % n]);
                let (e0, e1) = ((p - a).normalize_or_zero(), (b - p).normalize_or_zero());
                let (n0, n1) = (e0.perp(), e1.perp());
                let m = (n0 + n1).normalize_or_zero();
                let k = m.dot(n0).max(0.35);
                p + m * (amount / k)
            })
            .collect()
    };
    // Rings from back to front: (inset amount, z).
    let mut rings: Vec<(f32, f32)> = Vec::new();
    let bs = if bevel > 0.0 { bevel_segs.max(1) } else { 0 };
    for i in 0..bs {
        let a = i as f32 / bs as f32 * PI / 2.0;
        rings.push((bevel * (1.0 - a.sin()), -hz + bevel * (1.0 - a.cos())));
    }
    for i in 0..=segs.max(1) {
        rings.push((0.0, -hz + bevel + (depth - 2.0 * bevel) * i as f32 / segs.max(1) as f32));
    }
    for i in 1..=bs {
        let a = i as f32 / bs as f32 * PI / 2.0;
        rings.push((bevel * (1.0 - a.cos()), hz - bevel * (1.0 - a.sin())));
    }
    let mut g = Geo::new();
    let loops: Vec<&Vec<Vec2>> = std::iter::once(&outer).chain(&holes).collect();
    for l in &loops {
        let base = g.pos.len() as u32;
        let n = l.len() as u32;
        let mut perim = vec![0.0f32];
        for i in 0..l.len() {
            perim.push(perim[i] + l[i].distance(l[(i + 1) % l.len()]));
        }
        for (amount, z) in &rings {
            let pts = inset(l, *amount);
            for i in 0..=l.len() {
                let p = pts[i % l.len()];
                g.push_vertex(p.extend(*z), Vec3::Z, vec2(perim[i], hz - z));
            }
        }
        for r in 0..rings.len() as u32 - 1 {
            for i in 0..n {
                let a = base + r * (n + 1) + i;
                g.push_quad(a, a + 1, a + n + 2, a + n + 1);
            }
        }
    }
    for (front, (amount, z)) in [(false, rings[0]), (true, *rings.last().unwrap())] {
        let o = inset(&outer, amount);
        let hs: Vec<Vec<Vec2>> = holes.iter().map(|h| inset(h, amount)).collect();
        let tris = triangulate(&o, &hs);
        let base = g.pos.len() as u32;
        for p in o.iter().chain(hs.iter().flatten()) {
            g.push_vertex(p.extend(z), if front { Vec3::Z } else { Vec3::NEG_Z }, if front { vec2(p.x, -p.y) } else { vec2(-p.x, -p.y) });
        }
        for t in tris.chunks_exact(3) {
            if front { g.push_tri(base + t[0], base + t[1], base + t[2]) } else { g.push_tri(base + t[0], base + t[2], base + t[1]) }
        }
    }
    let mut g = done(g, true);
    g.compact();
    g.compute_normals(35.0);
    g
}

/// Orientation frames along a path with minimal twist. Returns `(position, right, up, forward)`.
pub fn frames(path: &[Vec3], closed: bool, up_hint: Vec3) -> Vec<(Vec3, Vec3, Vec3, Vec3)> {
    let n = path.len();
    let tangent = |i: usize| {
        let (a, b) = if closed {
            (path[(i + n - 1) % n], path[(i + 1) % n])
        } else {
            (path[i.saturating_sub(1)], path[(i + 1).min(n - 1)])
        };
        (b - a).normalize_or(Vec3::Y)
    };
    let t0 = tangent(0);
    let mut up = up_hint - t0 * up_hint.dot(t0);
    if up.length_squared() < 1e-6 {
        up = t0.any_orthonormal_vector();
    }
    up = up.normalize();
    let mut out = Vec::with_capacity(n);
    let mut prev = t0;
    for i in 0..n {
        let t = tangent(i);
        up = Quat::from_rotation_arc(prev, t) * up;
        up = (up - t * up.dot(t)).normalize_or(t.any_orthonormal_vector());
        out.push((path[i], t.cross(up), up, t));
        prev = t;
    }
    if closed && n > 2 {
        // Spread the leftover twist around the loop so the seam closes.
        let back = Quat::from_rotation_arc(prev, t0) * up;
        let angle = back.angle_between(out[0].2) * back.cross(out[0].2).dot(t0).signum();
        for (i, f) in out.iter_mut().enumerate() {
            let q = Quat::from_axis_angle(f.3, angle * i as f32 / n as f32);
            f.1 = q * f.1;
            f.2 = q * f.2;
        }
    }
    out
}

/// Sweeps a closed 2D cross-section along a path. `scale(t)` and `twist(t)` (degrees) vary along it.
pub fn sweep(section: &[Vec2], path: &[Vec3], closed: bool, caps: bool, scale: &dyn Fn(f32) -> Vec2, twist: &dyn Fn(f32) -> f32, smooth_angle: f32) -> Geo {
    let mut g = Geo::new();
    if section.len() < 3 || path.len() < 2 {
        return done(g, true);
    }
    let mut section = section.to_vec();
    if signed_area(&section) < 0.0 {
        section.reverse();
    }
    let fr = frames(path, closed, Vec3::Y);
    let n = section.len();
    let mut perim = vec![0.0f32];
    for i in 0..n {
        perim.push(perim[i] + section[i].distance(section[(i + 1) % n]));
    }
    let count = if closed { path.len() + 1 } else { path.len() };
    let mut along = 0.0;
    for k in 0..count {
        let i = k % path.len();
        if k > 0 {
            along += path[i].distance(path[(k - 1) % path.len()]);
        }
        let t = k as f32 / (count - 1) as f32;
        let (p, right, up, _) = fr[i];
        let (s, r) = (scale(t), Vec2::from_angle(twist(t).to_radians()));
        for j in 0..=n {
            let q = r.rotate(section[j % n] * s);
            g.push_vertex(p + right * q.x + up * q.y, Vec3::Y, vec2(perim[j], along));
        }
    }
    let row = n as u32 + 1;
    for k in 0..count as u32 - 1 {
        for j in 0..n as u32 {
            let a = k * row + j;
            g.push_quad(a, a + row, a + row + 1, a + 1);
        }
    }
    if caps && !closed {
        let tris = triangulate(&section, &[]);
        for (k, front) in [(0, true), (count - 1, false)] {
            let base = g.pos.len() as u32;
            for (j, q) in section.iter().enumerate() {
                let p = g.pos[k * row as usize + j];
                g.push_vertex(p, Vec3::Y, *q);
            }
            for t in tris.chunks_exact(3) {
                if front { g.push_tri(base + t[0], base + t[1], base + t[2]) } else { g.push_tri(base + t[0], base + t[2], base + t[1]) }
            }
        }
    }
    let mut g = done(g, true);
    if g.volume() < 0.0 && (closed || caps) {
        g.flip_winding();
    }
    g.compact();
    g.compute_normals(smooth_angle);
    g
}

/// Round tube along a path with a radius function.
pub fn tube(path: &[Vec3], radius: &dyn Fn(f32) -> f32, sides: u32, closed: bool, caps: bool) -> Geo {
    let circle: Vec<Vec2> = (0..sides.max(3)).map(|i| Vec2::from_angle(i as f32 / sides.max(3) as f32 * TAU)).collect();
    let mut g = sweep(&circle, path, closed, caps, &|t| Vec2::splat(radius(t).max(1e-5)), &|_| 0.0, 60.0);
    let mean = (0..=8).map(|i| radius(i as f32 / 8.0)).sum::<f32>() / 9.0;
    g.uv.iter_mut().for_each(|u| u.x *= mean);
    g
}

/// Skins a surface through a series of rings that all have the same point count.
pub fn loft(rings: &[Vec<Vec3>], closed_ring: bool, caps: bool, smooth_angle: f32) -> Result<Geo, String> {
    let Some(first) = rings.first() else { return Err("loft needs at least two rings".into()) };
    let n = first.len();
    if rings.len() < 2 || n < 2 {
        return Err("loft needs at least two rings of two or more points".into());
    }
    if let Some(i) = rings.iter().position(|r| r.len() != n) {
        return Err(format!("loft rings must all have the same number of points: ring 1 has {n}, ring {} has {}", i + 1, rings[i].len()));
    }
    let mut g = Geo::new();
    let cols = if closed_ring { n + 1 } else { n };
    let mut along = 0.0;
    for (k, r) in rings.iter().enumerate() {
        if k > 0 {
            along += (0..n).map(|i| r[i].distance(rings[k - 1][i])).sum::<f32>() / n as f32;
        }
        let mut across = 0.0;
        for j in 0..cols {
            if j > 0 {
                across += r[j % n].distance(r[j - 1]);
            }
            g.push_vertex(r[j % n], Vec3::Y, vec2(across, along));
        }
    }
    let row = cols as u32;
    for k in 0..rings.len() as u32 - 1 {
        for j in 0..row - 1 {
            let a = k * row + j;
            g.push_quad(a, a + row, a + row + 1, a + 1);
        }
    }
    if caps && closed_ring {
        for (k, front) in [(0, true), (rings.len() - 1, false)] {
            let r = &rings[k];
            let c = r.iter().sum::<Vec3>() / n as f32;
            let nrm = (0..n).map(|i| (r[i] - c).cross(r[(i + 1) % n] - c)).sum::<Vec3>().normalize_or(Vec3::Y);
            let (u, v) = nrm.any_orthonormal_pair();
            let flat: Vec<Vec2> = r.iter().map(|p| vec2((*p - c).dot(u), (*p - c).dot(v))).collect();
            let base = g.pos.len() as u32;
            for (p, q) in r.iter().zip(&flat) {
                g.push_vertex(*p, nrm, *q);
            }
            let ccw = signed_area(&flat) > 0.0;
            for t in triangulate(&flat, &[]).chunks_exact(3) {
                if front == ccw { g.push_tri(base + t[0], base + t[1], base + t[2]) } else { g.push_tri(base + t[0], base + t[2], base + t[1]) }
            }
        }
    }
    let mut g = done(g, true);
    if caps && closed_ring && g.volume() < 0.0 {
        g.flip_winding();
    }
    g.compact();
    g.compute_normals(smooth_angle);
    Ok(g)
}

/// Convex hull of a point cloud.
pub fn hull(points: &[Vec3]) -> Result<Geo, String> {
    let (lo, hi) = points.iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), p| (a.min(*p), b.max(*p)));
    let eps = (hi - lo).length() * 1e-5;
    let fail = || "hull needs at least four points that are not all on one plane".to_string();
    if points.len() < 4 {
        return Err(fail());
    }
    let far = |f: &dyn Fn(Vec3) -> f32| (0..points.len()).max_by(|a, b| f(points[*a]).total_cmp(&f(points[*b]))).unwrap();
    let a = far(&|p| -p.x);
    let b = far(&|p| p.distance_squared(points[a]));
    let ab = (points[b] - points[a]).normalize_or_zero();
    let c = far(&|p| (p - points[a]).cross(ab).length_squared());
    let n = ab.cross(points[c] - points[a]).normalize_or_zero();
    let d = far(&|p| (p - points[a]).dot(n).abs());
    if (points[d] - points[a]).dot(n).abs() < eps {
        return Err(fail());
    }
    let mut faces: Vec<[usize; 3]> = if (points[d] - points[a]).dot(n) > 0.0 { vec![[a, c, b], [a, b, d], [b, c, d], [c, a, d]] } else { vec![[a, b, c], [b, a, d], [c, b, d], [a, c, d]] };
    let plane = |f: &[usize; 3]| {
        let n = (points[f[1]] - points[f[0]]).cross(points[f[2]] - points[f[0]]).normalize_or_zero();
        (n, n.dot(points[f[0]]))
    };
    for (i, p) in points.iter().enumerate() {
        let visible: Vec<bool> = faces.iter().map(|f| { let (n, d) = plane(f); n.dot(*p) - d > eps }).collect();
        if !visible.contains(&true) {
            continue;
        }
        let mut edges = std::collections::HashSet::new();
        for (f, _) in faces.iter().zip(&visible).filter(|(_, v)| **v) {
            for k in 0..3 {
                let e = (f[k], f[(k + 1) % 3]);
                if !edges.remove(&(e.1, e.0)) {
                    edges.insert(e);
                }
            }
        }
        let mut it = visible.iter();
        faces.retain(|_| !*it.next().unwrap());
        let mut edges: Vec<_> = edges.into_iter().collect();
        edges.sort_unstable();
        faces.extend(edges.into_iter().map(|(a, b)| [a, b, i]));
    }
    let mut g = Geo { pos: points.to_vec(), idx: faces.iter().flatten().map(|i| *i as u32).collect(), ..Default::default() };
    g.fill_attributes();
    g.compact();
    g.compute_normals(20.0);
    crate::uv::box_project(&mut g, 1.0);
    Ok(g)
}

/// Smooth curve through control points (centripetal Catmull-Rom), evenly resampled to `count` points.
pub fn spline(points: &[Vec3], count: usize, closed: bool) -> Vec<Vec3> {
    let n = points.len();
    if n < 2 {
        return points.to_vec();
    }
    let get = |i: isize| -> Vec3 {
        if closed {
            points[i.rem_euclid(n as isize) as usize]
        } else if i < 0 {
            points[0] * 2.0 - points[1]
        } else if i >= n as isize {
            points[n - 1] * 2.0 - points[n - 2]
        } else {
            points[i as usize]
        }
    };
    let spans = if closed { n } else { n - 1 };
    let mut dense = Vec::new();
    for s in 0..spans as isize {
        let p = [get(s - 1), get(s), get(s + 1), get(s + 2)];
        let k = |a: Vec3, b: Vec3| a.distance(b).sqrt().max(1e-4);
        let t = [0.0, k(p[0], p[1]), k(p[0], p[1]) + k(p[1], p[2]), k(p[0], p[1]) + k(p[1], p[2]) + k(p[2], p[3])];
        for i in 0..24 {
            let x = t[1] + (t[2] - t[1]) * i as f32 / 24.0;
            let l = |a: Vec3, b: Vec3, ta: f32, tb: f32| a * ((tb - x) / (tb - ta)) + b * ((x - ta) / (tb - ta));
            let (a1, a2, a3) = (l(p[0], p[1], t[0], t[1]), l(p[1], p[2], t[1], t[2]), l(p[2], p[3], t[2], t[3]));
            let (b1, b2) = (l(a1, a2, t[0], t[2]), l(a2, a3, t[1], t[3]));
            dense.push(l(b1, b2, t[1], t[2]));
        }
    }
    dense.push(get(spans as isize));
    resample(&dense, count.max(2), closed)
}

/// Evenly spaced points along a polyline. For closed curves the duplicate end point is left out.
pub fn resample(path: &[Vec3], count: usize, closed: bool) -> Vec<Vec3> {
    let mut len = vec![0.0f32];
    for w in path.windows(2) {
        len.push(len.last().unwrap() + w[0].distance(w[1]));
    }
    let total = *len.last().unwrap();
    let div = if closed { count } else { count - 1 }.max(1) as f32;
    let mut seg = 0;
    (0..count)
        .map(|i| {
            let d = total * i as f32 / div;
            while seg + 2 < len.len() && len[seg + 1] < d {
                seg += 1;
            }
            let l = (len[seg + 1] - len[seg]).max(1e-9);
            path[seg].lerp(path[seg + 1], ((d - len[seg]) / l).clamp(0.0, 1.0))
        })
        .collect()
}
