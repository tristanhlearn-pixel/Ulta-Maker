//! Streamed terrain and vegetation.
//!
//! The height function is WGSL and runs on the GPU in batches of tiles; results come back a frame or
//! two later for meshes, colliders and placement, so nothing stalls. Distant tiles are coarser, and
//! every vertex slides toward the next level's shape before the switch, which leaves no cracks or pops.
use crate::env::MainCamera;
use crate::gpu::{self, Bind, Job};
use crate::mat::{self, Mat, MatSpec};
use crate::script::{Owned, assets, opts::*, world_api};
use crate::tex::{NOISE, swizzle};
use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use mlua::prelude::*;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// How far a level reaches, in multiples of its tile width.
const REACH: f32 = 1.9;

type Key = (u8, i32, i32);

#[derive(Clone)]
struct Layer {
    model: Arc<assets::Model>,
    id: String,
    count: u32,
    radius: f32,
    cell: f32,
    scale: Vec2,
    align: f32,
    sink: f32,
    collide: bool,
    shadows: bool,
    src: Arc<String>,
    user: Vec<Vec4>,
    seed: u32,
}

struct Cell {
    root: Entity,
    items: Vec<Transform>,
    /// Entity holding each LOD's instances, if currently spawned.
    lods: Vec<Option<Entity>>,
    bodies: Option<Entity>,
}

struct Tile {
    entity: Entity,
}

#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct Stamp {
    a: [f32; 4],
    b: [f32; 4],
    k: [f32; 4],
}

#[derive(Resource)]
pub struct Terrain {
    size: f32,
    cells: u32,
    detail: f32,
    view: f32,
    src: Arc<String>,
    user: Vec<Vec4>,
    map: Arc<Vec<[f32; 2]>>,
    map_res: u32,
    material: Option<Mat>,
    cam_slot: usize,
    collide: bool,
    tiles: HashMap<Key, Tile>,
    target: Vec<Key>,
    jobs: Vec<(Job, Vec<Key>, u32)>,
    /// Finest-level heights, (cells+3)² including a one-sample border.
    heights: HashMap<(i32, i32), Arc<Vec<f32>>>,
    ground: HashMap<(i32, i32), Entity>,
    stamps: Vec<Stamp>,
    /// Strips kept free of scatter: ends, radius, and the plant height from which it applies.
    clears: Vec<(Vec2, Vec2, f32, f32)>,
    /// Bumped when stamps change, so results computed before are thrown away.
    version: u32,
    dirty: HashSet<Key>,
    layers: Vec<Layer>,
    plots: HashMap<(usize, i32, i32), Option<Cell>>,
    plot_jobs: Vec<(Job, usize, Vec<(i32, i32)>, u32)>,
    pub material_id: String,
}

/// Rain erosion on a square height map: droplets run downhill, carving where they speed up and
/// dropping sediment where they slow. Also returns how much water passed each point.
pub fn erode(h: &mut [f32], n: usize, cell: f32, drops: u32, seed: u32) -> Vec<f32> {
    let mut flow = vec![0f32; n * n];
    let mut rng = ugeo::noise::Rng::new(seed as u64 + 77);
    // Work in units where one cell is one metre, so settings behave the same at any scale.
    h.iter_mut().for_each(|x| *x /= cell);
    const R: i32 = 3;
    let mut brush = Vec::new();
    let mut total = 0.0;
    for y in -R..=R {
        for x in -R..=R {
            let w = (R as f32 - ((x * x + y * y) as f32).sqrt()).max(0.0);
            if w > 0.0 {
                brush.push((x, y, w));
                total += w;
            }
        }
    }
    let at = |h: &[f32], x: f32, y: f32| {
        let (i, j) = (x as usize, y as usize);
        let (u, v) = (x.fract(), y.fract());
        let k = i + j * n;
        let (a, b, c, d) = (h[k], h[k + 1], h[k + n], h[k + n + 1]);
        (a * (1.0 - u) * (1.0 - v) + b * u * (1.0 - v) + c * (1.0 - u) * v + d * u * v, vec2((b - a) * (1.0 - v) + (d - c) * v, (c - a) * (1.0 - u) + (d - b) * u))
    };
    let lim = n as f32 - 2.0;
    for _ in 0..drops {
        let mut p = vec2(rng.range(1.0, lim), rng.range(1.0, lim));
        let (mut dir, mut speed, mut water, mut load) = (Vec2::ZERO, 1.0f32, 1.0f32, 0.0f32);
        for _ in 0..64 {
            let (h0, g) = at(h, p.x, p.y);
            dir = (dir * 0.08 - g * 0.92).normalize_or(vec2(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)));
            let q = p + dir;
            if q.x < 1.0 || q.y < 1.0 || q.x >= lim || q.y >= lim {
                break;
            }
            let k = p.x as usize + p.y as usize * n;
            flow[k] += water;
            let dh = at(h, q.x, q.y).0 - h0;
            // Cliffs would otherwise fill a drop with more rock than any slope below can take.
            let cap = (-dh).clamp(0.008, 0.5) * speed.min(4.0) * water * 1.6;
            let (u, v) = (p.x.fract(), p.y.fract());
            if load > cap || dh > 0.0 {
                // Never build higher than the ground just left, or spikes grow and feed on themselves.
                let d = if dh > 0.0 { (dh * 0.9).min(load) } else { ((load - cap) * 0.25).min(0.02 - dh * 0.4) };
                load -= d;
                h[k] += d * (1.0 - u) * (1.0 - v);
                h[k + 1] += d * u * (1.0 - v);
                h[k + n] += d * (1.0 - u) * v;
                h[k + n + 1] += d * u * v;
            } else {
                let d = ((cap - load) * 0.32).min(-dh * 0.5);
                // Water cannot dig below where it is about to flow, so valleys drain instead of
                // turning into pits.
                let floor = h0 + dh;
                for (x, y, w) in &brush {
                    let (i, j) = (p.x as i32 + x, p.y as i32 + y);
                    if i >= 0 && j >= 0 && (i as usize) < n && (j as usize) < n {
                        let v = &mut h[i as usize + j as usize * n];
                        let take = (d * w / total).min(*v - floor).max(0.0);
                        *v -= take;
                        load += take;
                    }
                }
            }
            speed = (speed * speed - dh * 6.0).max(0.0).sqrt().min(8.0);
            water *= 0.985;
            p = q;
        }
    }
    h.iter_mut().for_each(|x| *x *= cell);
    // Flow spans many orders of magnitude; its logarithm is what the eye reads as streams.
    let top = flow.iter().copied().fold(1.0f32, f32::max).ln_1p();
    flow.iter_mut().for_each(|f| *f = (f.ln_1p() / top).clamp(0.0, 1.0));
    flow
}

fn decl(u: &[(String, Vec4, u8)]) -> String {
    u.iter().enumerate().map(|(i, u)| format!("    let {} = G.user[{i}]{};\n", u.0, swizzle(u.2))).collect()
}

fn source(functions: &str, uniforms: &str, height: &str) -> String {
    include_str!("shaders/terrain.wgsl").replace("//@NOISE", NOISE).replace("//@FUNCTIONS", functions).replace("//@UNIFORMS", uniforms).replace("//@HEIGHT", height)
}

fn globals(n: [u32; 4], m: [f32; 4], user: &[Vec4]) -> Vec<u8> {
    let mut b: Vec<u8> = bytemuck::cast_slice(&n).to_vec();
    b.extend_from_slice(bytemuck::cast_slice(&m));
    for i in 0..16 {
        b.extend_from_slice(bytemuck::cast_slice(&user.get(i).copied().unwrap_or_default().to_array()));
    }
    b
}

/// How far around the camera the ground takes part in bounced light.
const PATCH: f32 = 96.0;

impl Terrain {
    fn tile_size(&self, l: u8) -> f32 {
        self.cells as f32 * self.detail * (1u32 << l) as f32
    }

    fn side(&self) -> u32 {
        self.cells + 3
    }

    fn near_stamps(&self, lo: Vec2, hi: Vec2) -> Vec<Stamp> {
        self.stamps.iter().filter(|s| { let r = Vec2::splat(s.k[0] * 1.6 + s.k[1]); let (a, b) = (vec2(s.a[0], s.a[2]), vec2(s.b[0], s.b[2])); (a.min(b) - r).cmplt(hi).all() && (a.max(b) + r).cmpgt(lo).all() }).copied().collect()
    }

    /// Starts evaluating heights for `(origin, step)` tiles.
    fn grid_job(&self, w: &mut World, t: &[(Vec2, f32)]) -> Result<Job, String> {
        let side = self.side();
        let (lo, hi) = t.iter().fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(a, b), (o, s)| (a.min(*o), b.max(*o + *s * side as f32)));
        let mut st = self.near_stamps(lo, hi);
        let g = globals([t.len() as u32, side, st.len() as u32, self.map_res], [self.size, 0.0, 0.0, 0.0], &self.user);
        if st.is_empty() { st.push(bytemuck::Zeroable::zeroed()); }
        let tiles: Vec<[f32; 4]> = t.iter().map(|(o, s)| [o.x, o.y, *s, 0.0]).collect();
        let row = side.div_ceil(4);
        gpu::start(w, &self.src, "grid", &[Bind::Uniform(&g), Bind::Storage(bytemuck::cast_slice(&tiles)), Bind::Out((row * side * t.len() as u32 * 16) as u64), Bind::Storage(bytemuck::cast_slice(&self.map)), Bind::Storage(bytemuck::cast_slice(&st))], [row.div_ceil(4), side.div_ceil(8), t.len() as u32])
    }

    fn unpack(&self, raw: &[u8], i: usize) -> Vec<f32> {
        let side = self.side() as usize;
        let row = side.div_ceil(4) * 4;
        let all: &[f32] = bytemuck::cast_slice(raw);
        (0..side * side).map(|k| all[i * row * side + k / side * row + k % side]).collect()
    }

    fn origin(&self, k: Key) -> Vec2 {
        vec2(k.1 as f32, k.2 as f32) * self.tile_size(k.0)
    }

    fn request(&mut self, w: &mut World, keys: Vec<Key>) -> Result<(), String> {
        let t: Vec<(Vec2, f32)> = keys.iter().map(|k| { let s = self.detail * (1u32 << k.0) as f32; (self.origin(*k) - s, s) }).collect();
        let j = self.grid_job(w, &t)?;
        self.jobs.push((j, keys, self.version));
        Ok(())
    }

    /// Exact ground height, matching the visible mesh. Computes the tile first if it is not loaded.
    pub fn height(&mut self, w: &mut World, x: f32, z: f32) -> Result<f32, String> {
        let s = self.tile_size(0);
        let c = ((x / s).floor() as i32, (z / s).floor() as i32);
        let h = match self.heights.get(&c) {
            Some(h) => h.clone(),
            None => {
                let d = self.detail;
                let raw = self.grid_job(w, &[(vec2(c.0 as f32, c.1 as f32) * s - d, d)])?.wait()?;
                let h = Arc::new(self.unpack(&raw[0], 0));
                self.heights.insert(c, h.clone());
                h
            }
        };
        let (u, v) = ((x - c.0 as f32 * s) / self.detail, (z - c.1 as f32 * s) / self.detail);
        let (i, j) = ((u as usize).min(self.cells as usize - 1), (v as usize).min(self.cells as usize - 1));
        let (fu, fv) = (u - i as f32, v - j as f32);
        let n = self.side() as usize;
        let at = |i: usize, j: usize| h[(j + 1) * n + i + 1];
        let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
        // Same diagonal as the mesh.
        Ok(if fu > fv { a + (b - a) * fu + (d - b) * fv } else { a + (c - a) * fv + (d - c) * fu })
    }

    /// Changes whenever [`Terrain::patch`] would give something else.
    pub fn patch_key(&self, at: Vec3) -> u64 {
        gpu::hash(((at / 24.0).round().as_ivec3().with_y(0), self.version, self.near(at).filter(|c| self.heights.contains_key(c)).count()))
    }

    fn near(&self, at: Vec3) -> impl Iterator<Item = (i32, i32)> {
        let s = self.tile_size(0);
        let (a, b) = (((at.xz() - PATCH) / s).floor().as_ivec2(), ((at.xz() + PATCH) / s).floor().as_ivec2());
        (a.x..=b.x).flat_map(move |x| (a.y..=b.y).map(move |z| (x, z)))
    }

    /// The ground around a place as a coarse mesh, as far as its heights have been computed.
    pub fn patch(&self, at: Vec3) -> ugeo::Geo {
        const STEP: f32 = 4.0;
        let (n, s) = ((PATCH * 2.0 / STEP) as i32, self.tile_size(0));
        let base = (at.xz() / 24.0).round() * 24.0 - PATCH;
        let height = |i: i32, j: i32| -> Option<Vec3> {
            let p = base + vec2(i as f32, j as f32) * STEP;
            let c = (p / s).floor();
            let h = self.heights.get(&(c.x as i32, c.y as i32))?;
            let q = ((p - c * s) / self.detail).as_uvec2().min(UVec2::splat(self.cells)).as_usizevec2();
            Some(vec3(p.x, h[(q.y + 1) * self.side() as usize + q.x + 1], p.y))
        };
        let (mut pos, mut faces) = (Vec::new(), Vec::new());
        let mut ids = vec![None; ((n + 1) * (n + 1)) as usize];
        for j in 0..=n { for i in 0..=n { if let Some(p) = height(i, j) { ids[(j * (n + 1) + i) as usize] = Some(pos.len() as u32); pos.push(p); } } }
        for j in 0..n { for i in 0..n {
            let at = |i: i32, j: i32| ids[(j * (n + 1) + i) as usize];
            if let (Some(a), Some(b), Some(c), Some(d)) = (at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)) { faces.push(vec![a, b, c, d]); }
        } }
        ugeo::poly::Poly::from_faces(pos, faces).map(|p| p.to_geo(180.0)).unwrap_or_default()
    }

    fn mesh(&self, k: Key, h: &[f32]) -> Mesh {
        let n = self.side() as usize;
        let c = self.cells as usize;
        let step = self.detail * (1u32 << k.0) as f32;
        let o = self.origin(k);
        let at = |i: i32, j: i32| h[((j + 1) as usize) * n + (i + 1) as usize];
        let reach = self.tile_size(k.0) * REACH;
        let count = (c + 1) * (c + 1);
        let (mut pos, mut nrm, mut uv, mut morph) = (Vec::with_capacity(count), Vec::with_capacity(count), Vec::with_capacity(count), Vec::with_capacity(count));
        for j in 0..=c as i32 {
            for i in 0..=c as i32 {
                let y = at(i, j);
                pos.push([i as f32 * step, y, j as f32 * step]);
                nrm.push(vec3(at(i - 1, j) - at(i + 1, j), 2.0 * step, at(i, j - 1) - at(i, j + 1)).normalize().to_array());
                uv.push([o.x + i as f32 * step, o.y + j as f32 * step]);
                let coarse = match (i & 1, j & 1) {
                    (0, 0) => y,
                    (1, 0) => (at(i - 1, j) + at(i + 1, j)) * 0.5,
                    (0, 1) => (at(i, j - 1) + at(i, j + 1)) * 0.5,
                    _ => (at(i - 1, j - 1) + at(i + 1, j + 1)) * 0.5,
                };
                morph.push([coarse - y, reach]);
            }
        }
        let row = c as u32 + 1;
        let mut idx = Vec::with_capacity(c * c * 6);
        for j in 0..c as u32 {
            for i in 0..c as u32 {
                let a = (j * row + i) as u16;
                let (b, d, e) = (a + 1, a + row as u16, a + row as u16 + 1);
                idx.extend([a, d, e, a, e, b]);
            }
        }
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_1, morph);
        m.insert_indices(Indices::U16(idx));
        m
    }

    fn plot_job(&self, w: &mut World, l: usize, cells: &[(i32, i32)]) -> Result<Job, String> {
        let y = &self.layers[l];
        let (lo, hi) = cells.iter().fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(a, b), c| { let p = vec2(c.0 as f32, c.1 as f32) * y.cell; (a.min(p), b.max(p + y.cell)) });
        let mut st = self.near_stamps(lo, hi);
        let g = globals([cells.len() as u32, y.count, st.len() as u32, self.map_res], [self.size, y.scale.x, y.scale.y, 0.0], &y.user);
        if st.is_empty() { st.push(bytemuck::Zeroable::zeroed()); }
        let t: Vec<[f32; 4]> = cells.iter().map(|c| [c.0 as f32 * y.cell, c.1 as f32 * y.cell, y.cell, y.seed as f32 * 13.0 + 1.0]).collect();
        gpu::start(w, &y.src, "place", &[Bind::Uniform(&g), Bind::Storage(bytemuck::cast_slice(&t)), Bind::Out((y.count * cells.len() as u32 * 32) as u64), Bind::Storage(bytemuck::cast_slice(&self.map)), Bind::Storage(bytemuck::cast_slice(&st))], [y.count.div_ceil(64), cells.len() as u32, 1])
    }
}

/// Everything within one tile's level range is split; the rest is drawn at that level.
fn select(t: &Terrain, l: u8, x: i32, z: i32, eye: Vec3, out: &mut Vec<Key>) {
    let s = t.tile_size(l);
    let lo = vec2(x as f32, z as f32) * s;
    if t.size > 0.0 && ((lo + s).cmple(Vec2::splat(-t.size * 0.5)).any() || lo.cmpge(Vec2::splat(t.size * 0.5)).any()) {
        return;
    }
    let p = vec2(eye.x, eye.z);
    let flat = (lo - p).max(p - lo - s).max(Vec2::ZERO).length();
    if flat > t.view {
        return;
    }
    let d = vec2(flat, eye.y).length();
    if l > 0 && d < t.tile_size(l - 1) * REACH {
        for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            select(t, l - 1, x * 2 + a, z * 2 + b, eye, out);
        }
    } else {
        out.push((l, x, z));
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, stream.before(bevy::transform::TransformSystems::Propagate));
}

pub fn unload(w: &mut World) {
    let Some(t) = w.remove_resource::<Terrain>() else { return };
    let e = t.tiles.values().map(|t| t.entity).chain(t.ground.values().copied()).chain(t.plots.values().flatten().map(|c| c.root));
    e.for_each(|e| { w.despawn(e); });
}

/// Set when streaming should finish within the frame instead of over several (headless runs).
#[derive(Resource)]
pub struct Blocking;

fn stream(w: &mut World) {
    let Some(mut t) = w.remove_resource::<Terrain>() else { return };
    let block = w.contains_resource::<Blocking>();
    if let Err(e) = step(w, &mut t, block) {
        error!("terrain: {e}");
    } else {
        w.insert_resource(t);
    }
}

/// Runs streaming to completion, for loading screens and scene starts.
pub fn settle(w: &mut World) {
    let Some(mut t) = w.remove_resource::<Terrain>() else { return };
    for _ in 0..64 {
        match step(w, &mut t, true) {
            Ok(true) => break,
            Ok(false) => {}
            Err(e) => { error!("terrain: {e}"); return; }
        }
    }
    w.insert_resource(t);
}

/// Returns true when nothing is left to load for the current position.
fn step(w: &mut World, t: &mut Terrain, block: bool) -> Result<bool, String> {
    let Ok(cam) = w.query_filtered::<&Transform, With<MainCamera>>().single(w).map(|c| c.translation) else { return Ok(true) };
    let below = t.height(w, cam.x, cam.z)?;
    let eye = vec3(cam.x, (cam.y - below).max(0.0), cam.z);
    if let Some(m) = &t.material {
        let slot = t.cam_slot;
        // Untouched uniforms must not re-upload the material.
        let mut same = true;
        let v = eye.extend(0.0);
        if let Mat::Warp(h) = m { same = w.resource::<Assets<mat::WarpMat>>().get(h).is_some_and(|m| m.params.user[slot].distance(v) < 0.02); }
        if !same { mat::edit(w, m, |p| p.user[slot] = v); }
    }

    // Finished height tiles.
    let mut i = 0;
    while i < t.jobs.len() {
        let raw = if block { let (j, k, v) = t.jobs.swap_remove(i); Some((j.wait()?, k, v)) } else { match t.jobs[i].0.poll() { Some(r) => { let (_, k, v) = t.jobs.swap_remove(i); Some((r, k, v)) } None => { i += 1; None } } };
        let Some((raw, keys, version)) = raw else { continue };
        if version != t.version {
            continue;
        }
        let hs: Vec<Vec<f32>> = (0..keys.len()).map(|i| t.unpack(&raw[0], i)).collect();
        let meshes: Vec<Mesh> = keys.par_iter().zip(&hs).map(|(k, h)| t.mesh(*k, h)).collect();
        for ((k, h), m) in keys.into_iter().zip(hs).zip(meshes) {
            if k.0 == 0 {
                t.heights.insert((k.1, k.2), Arc::new(h));
            }
            let mesh = w.resource_mut::<Assets<Mesh>>().add(m);
            let o = t.origin(k);
            t.dirty.remove(&k);
            match t.tiles.get(&k) {
                // Refreshed after a stamp: swap the mesh in place.
                Some(old) => { w.entity_mut(old.entity).insert(Mesh3d(mesh)); }
                None => {
                    let mut e = w.spawn((Owned, Transform::from_xyz(o.x, 0.0, o.y), Visibility::Hidden, Mesh3d(mesh)));
                    t.material.as_ref().unwrap().insert(&mut e);
                    let entity = e.id();
                    t.tiles.insert(k, Tile { entity });
                }
            }
        }
    }

    // Swap to a new set of tiles only once all of it is ready, so there is never a hole.
    let pending = |t: &Terrain, k: &Key| t.jobs.iter().any(|j| j.2 == t.version && j.1.contains(k));
    let ready = t.target.iter().all(|k| t.tiles.contains_key(k));
    let mut idle = true;
    if ready {
        let want: HashSet<Key> = t.target.iter().copied().collect();
        if !want.is_empty() {
            let gone: Vec<Key> = t.tiles.keys().filter(|k| !want.contains(k)).copied().collect();
            for k in gone { w.despawn(t.tiles.remove(&k).unwrap().entity); }
            for x in t.tiles.values() {
                if w.get::<Visibility>(x.entity) == Some(&Visibility::Hidden) { w.entity_mut(x.entity).insert(Visibility::Inherited); }
            }
        }
        let mut top = 0u8;
        while t.tile_size(top) * REACH < t.view && top < 14 { top += 1; }
        let s = t.tile_size(top);
        let c = ((eye.x / s).floor() as i32, (eye.z / s).floor() as i32);
        let r = (t.view / s).ceil() as i32;
        let mut next = Vec::new();
        for z in -r..=r { for x in -r..=r { select(t, top, c.0 + x, c.1 + z, eye, &mut next); } }
        t.target = next;
    }
    let mut need: Vec<Key> = t.target.iter().filter(|k| !t.tiles.contains_key(k) || t.dirty.contains(k)).filter(|k| !pending(t, k)).copied().collect();
    if !need.is_empty() || !t.jobs.is_empty() {
        idle = false;
    }
    need.sort_by_key(|k| k.0);
    if t.jobs.len() < 3 || block {
        for batch in need.chunks(24).take(if block { usize::MAX } else { 1 }) { t.request(w, batch.to_vec())?; }
    }

    // Colliders under everything that can move.
    if t.collide {
        let s = t.tile_size(0);
        let mut want: HashSet<(i32, i32)> = HashSet::new();
        let mut near = |p: Vec3, r: f32| {
            for (a, b) in [(-r, -r), (r, -r), (-r, r), (r, r)] { want.insert((((p.x + a) / s).floor() as i32, ((p.z + b) / s).floor() as i32)); }
        };
        near(cam, 12.0);
        let bodies: Vec<Vec3> = w.query::<(&RigidBody, &Transform)>().iter(w).filter(|(b, _)| **b != RigidBody::Static).map(|x| x.1.translation).collect();
        bodies.into_iter().for_each(|p| near(p, 8.0));
        let old: Vec<(i32, i32)> = t.ground.keys().filter(|k| !want.contains(k)).copied().collect();
        // A little slack keeps border-crossers from thrashing colliders.
        if old.len() > 12 { for k in old { w.despawn(t.ground.remove(&k).unwrap()); } }
        for k in want {
            if t.ground.contains_key(&k) { continue; }
            if t.size > 0.0 && (vec2(k.0 as f32, k.1 as f32).abs() * s).max_element() > t.size * 0.5 + s { continue; }
            t.height(w, (k.0 as f32 + 0.5) * s, (k.1 as f32 + 0.5) * s)?;
            let h = t.heights[&k].clone();
            let n = t.side() as usize;
            let c = t.cells as usize;
            let rows: Vec<Vec<f32>> = (0..=c).map(|x| (0..=c).map(|z| h[(z + 1) * n + x + 1]).collect()).collect();
            let e = w.spawn((Owned, Name::new("ground"), Transform::from_xyz((k.0 as f32 + 0.5) * s, 0.0, (k.1 as f32 + 0.5) * s), RigidBody::Static, Collider::heightfield(rows, vec3(s, 1.0, s)), Friction::new(0.8), CollisionLayers::from_bits(1, u32::MAX))).id();
            t.ground.insert(k, e);
        }
    }
    if t.heights.len() > 1500 {
        let keep: HashSet<(i32, i32)> = t.ground.keys().copied().collect();
        t.heights.retain(|k, _| keep.contains(k));
    }
    idle &= scatter(w, t, cam, block)?;
    Ok(idle)
}

/// Instances by cell. A cell only holds the LODs that can currently be seen from where the camera is.
fn scatter(w: &mut World, t: &mut Terrain, cam: Vec3, block: bool) -> Result<bool, String> {
    let mut i = 0;
    while i < t.plot_jobs.len() {
        let done = if block { let (j, l, c, v) = t.plot_jobs.swap_remove(i); Some((j.wait()?, l, c, v)) } else { match t.plot_jobs[i].0.poll() { Some(r) => { let (_, l, c, v) = t.plot_jobs.swap_remove(i); Some((r, l, c, v)) } None => { i += 1; None } } };
        let Some((raw, l, cells, version)) = done else { continue };
        let y = t.layers[l].clone();
        let v: &[[f32; 4]] = bytemuck::cast_slice(&raw[0]);
        for (ci, c) in cells.into_iter().enumerate() {
            if version != t.version {
                t.plots.remove(&(l, c.0, c.1));
                continue;
            }
            let o = vec3(c.0 as f32 * y.cell, 0.0, c.1 as f32 * y.cell);
            let tall = y.model.max.y - y.model.min.y;
            let clears: Vec<_> = t.clears.iter().filter(|q| { let (lo, hi) = (q.0.min(q.1) - q.2, q.0.max(q.1) + q.2); o.xz().cmplt(hi).all() && (o.xz() + y.cell).cmpgt(lo).all() }).copied().collect();
            let items: Vec<Transform> = (0..y.count as usize)
                .filter_map(|i| {
                    let k = (i + ci * y.count as usize) * 2;
                    let (p, n) = (Vec4::from(v[k]), Vec4::from(v[k + 1]));
                    let bare = clears.iter().any(|(a, b, r, h)| { let (d, q) = (*b - *a, p.xz() - *a); let k = (q.dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0); tall * p.w >= *h && (q - d * k).length_squared() < r * r });
                    (p.w > 0.0 && !bare).then(|| {
                        let up = Quat::IDENTITY.slerp(Quat::from_rotation_arc(Vec3::Y, n.truncate().normalize_or(Vec3::Y)), y.align);
                        Transform { translation: p.truncate() - o - up * Vec3::Y * y.sink * p.w, rotation: up * Quat::from_rotation_y(n.w), scale: Vec3::splat(p.w) }
                    })
                })
                .collect();
            let root = w.spawn((Owned, Name::new(format!("scatter {}", y.id)), Transform::from_translation(o), Visibility::default())).id();
            let n = y.model.ranges.len() + 1;
            t.plots.insert((l, c.0, c.1), Some(Cell { root, items, lods: vec![None; n], bodies: None }));
        }
    }
    let mut idle = t.plot_jobs.is_empty();
    for l in 0..t.layers.len() {
        let y = t.layers[l].clone();
        let r = (y.radius / y.cell).ceil() as i32;
        let c = ((cam.x / y.cell).floor() as i32, (cam.z / y.cell).floor() as i32);
        let gap = |k: (i32, i32)| { let lo = vec2(k.0 as f32, k.1 as f32) * y.cell; let p = vec2(cam.x, cam.z); ((lo - p).max(p - lo - y.cell).max(Vec2::ZERO).length(), (lo - p).abs().max((lo + y.cell - p).abs()).length()) };
        let mut need: Vec<(i32, i32)> = Vec::new();
        for z in -r..=r {
            for x in -r..=r {
                let k = (c.0 + x, c.1 + z);
                let mid = (vec2(k.0 as f32, k.1 as f32) + 0.5) * y.cell;
                if gap(k).0 <= y.radius && !t.plots.contains_key(&(l, k.0, k.1)) && (t.size <= 0.0 || mid.abs().max_element() < t.size * 0.5) { need.push(k); }
            }
        }
        need.sort_by(|a, b| gap(*a).0.total_cmp(&gap(*b).0));
        if !need.is_empty() {
            idle = false;
            let per = (60_000 / y.count.max(1)).clamp(1, 64) as usize;
            for b in need.chunks(per).take(if block { usize::MAX } else { 1 }) {
                if t.plot_jobs.len() > 4 && !block { break; }
                let j = t.plot_job(w, l, b)?;
                b.iter().for_each(|k| { t.plots.insert((l, k.0, k.1), None); });
                t.plot_jobs.push((j, l, b.to_vec(), t.version));
            }
        }
        // Retire far cells, and adjust which LODs near ones carry.
        let keys: Vec<(usize, i32, i32)> = t.plots.keys().filter(|k| k.0 == l).copied().collect();
        let mut budget = if block { usize::MAX } else { 4000 };
        for k in keys {
            let (near, far) = gap((k.1, k.2));
            if near > y.radius + y.cell * 1.5 {
                if let Some(Some(cell)) = t.plots.get(&k) { let r = cell.root; w.despawn(r); t.plots.remove(&k); }
                continue;
            }
            let Some(Some(cell)) = t.plots.get_mut(&k) else { continue };
            let n = y.model.ranges.len() + 1;
            let big = y.scale.y.max(1.0);
            let small = y.scale.x.min(1.0) * 0.9;
            for lod in 0..n {
                let from = if lod == 0 { 0.0 } else { y.model.ranges[lod - 1] * small * 0.9 };
                let to = if lod + 1 < n { y.model.ranges[lod] * big } else { y.radius };
                let margin = y.cell * 0.5;
                let show = near - margin <= to && far + margin >= from;
                match (show, cell.lods[lod]) {
                    (true, None) => {
                        if budget < cell.items.len() { idle = false; continue; }
                        budget -= cell.items.len();
                        let mut parts = Vec::new();
                        for node in &y.model.nodes {
                            for p in &node.parts {
                                let m = w.resource::<assets::Assets_>().materials.get(&p.mat).cloned().ok_or_else(|| format!("material {} is missing", p.mat))?;
                                parts.push((p.lods[lod].clone(), m, node.tf));
                            }
                        }
                        let group = w.spawn((Transform::IDENTITY, Visibility::default(), ChildOf(cell.root))).id();
                        for it in &cell.items {
                            // Half-octave size classes: thousands of instances share a handful of ranges.
                            let class = 2f32.powf((it.scale.x.max(0.01).log2() * 2.0).round() * 0.5);
                            let vis = world_api::range(&y.model.ranges, lod, y.radius, class);
                            // Fade at the view radius itself, whatever the instance's size.
                            let vis = vis.map(|mut v| { if lod + 1 == n { v.end_margin = y.radius * 0.88..y.radius; } v });
                            for (mesh, m, tf) in &parts {
                                let mut e = w.spawn((Mesh3d(mesh.clone()), *it * *tf, ChildOf(group)));
                                m.insert(&mut e);
                                if let Some(v) = &vis { e.insert(v.clone()); }
                                if !y.shadows || lod >= 2 { e.insert(bevy::light::NotShadowCaster); }
                            }
                        }
                        cell.lods[lod] = Some(group);
                    }
                    (false, Some(g)) => { w.despawn(g); cell.lods[lod] = None; }
                    _ => {}
                }
            }
            if y.collide {
                let close = near < 24.0;
                if close && cell.bodies.is_none() {
                    let col = world_api::model_collider(w, &y.id, &y.model)?;
                    let g = w.spawn((Transform::IDENTITY, Visibility::default(), ChildOf(cell.root))).id();
                    for it in &cell.items { w.spawn((*it, RigidBody::Static, col.clone(), Friction::new(0.7), CollisionLayers::from_bits(1, u32::MAX), ChildOf(g))); }
                    cell.bodies = Some(g);
                } else if near > 48.0 && let Some(b) = cell.bodies.take() {
                    w.despawn(b);
                }
            }
        }
    }
    Ok(idle)
}

// ---------------------------------------------------------------- definition

/// Generates surface code that paints texture layers over each other with height-aware edges.
fn paint(layers: &LuaTable, what: &str) -> LuaResult<(String, Vec<(String, String)>, Vec<String>)> {
    let mut code = String::from("    let slope = 1.0 - c.wnormal.y; let h = c.wpos.y; let far = smoothstep(25.0, 160.0, c.dist); let vfar = smoothstep(260.0, 1100.0, c.dist);\n    let brk = fbm2(c.wpos.xz * 0.045, 4) * 0.5 + fbm2(c.wpos.xz * 0.6, 3) * 0.22;\n    let flow = max(c.color.a - 1.0, 0.0);\n    var alb = vec3<f32>(0.0); var nm = vec3<f32>(0.0); var rg = 0.9; var hgt = 0.5; var spec = 0.3;\n");
    let mut tex = Vec::new();
    let mut names = Vec::new();
    let list: Vec<LuaTable> = layers.sequence_values().collect::<LuaResult<_>>()?;
    if list.len() > 4 {
        return err(format!("{what}: at most 4 layers; combine more in a custom material"));
    }
    for (i, l) in list.into_iter().enumerate() {
        let o = Opts::new(Some(l), format!("{what} layer {}", i + 1));
        let size = o.f("size", 4.0)?;
        let rough = o.f("rough", 0.92)?;
        let tint = o.col("tint", Vec3::ONE)?;
        let steep = o.flag("triplanar", false)?;
        let mut w = String::from("1.0");
        if let Some(r) = o.get::<V2>("slope")? { w += &format!(" * smoothstep({:?}, {:?}, slope + brk * 0.12)", r.0.x, r.0.y.max(r.0.x + 0.001)); }
        if let Some(r) = o.get::<V2>("above")? { w += &format!(" * smoothstep({:?}, {:?}, h + brk * {:?})", r.0.x, r.0.y.max(r.0.x + 0.001), (r.0.y - r.0.x).abs() * 0.8); }
        if let Some(r) = o.get::<V2>("below")? { w += &format!(" * (1.0 - smoothstep({:?}, {:?}, h + brk * {:?}))", r.0.x, r.0.y.max(r.0.x + 0.001), (r.0.y - r.0.x).abs() * 0.8); }
        if let Some(r) = o.s("rule")? { w += &format!(" * sat({r})"); }
        let color = o.get::<Col>("color")?;
        let (a, n) = (format!("la{i}"), format!("ln{i}"));
        code += "    {\n";
        // Two copies at offsets that drift with slow noise, so the tile never lines up with itself.
        let sample = |uv: &str| format!("let q = {uv}; let dx = dpdx(q); let dy = dpdy(q); let uk = noise2(q * 0.31) * 4.0 + 4.0; let ui = floor(uk); let oa = q + sin(vec2<f32>(3.0, 7.0) * ui); let ob = q + sin(vec2<f32>(3.0, 7.0) * (ui + 1.0)); let na = {n}_grad(oa, dx, dy); let nb = {n}_grad(ob, dx, dy); let um = smoothstep(0.2, 0.8, fract(uk) - 0.3 * (na.w - nb.w)); tn = mix(na, nb, um); ta = mix(mix({a}_grad(oa, dx, dy), {a}_grad(ob, dx, dy), um), {a}_grad(q * 0.19 + 0.37, dx * 0.19, dy * 0.19), far * 0.6); if far > 0.0 {{ let n2 = {n}_grad(q * 0.17 + 0.37, dx * 0.17, dy * 0.17); let n3 = {n}_grad(q * 0.029 + 0.11, dx * 0.029, dy * 0.029); let big = mix(n2, n3, vfar); tn = mix(tn, vec4<f32>((big.xy - 0.5) * (1.0 + vfar * 0.8) + 0.5, big.z, big.w), far); ta = vec4<f32>(ta.rgb * mix(1.0, 0.62 + 0.76 * mix(n2.w, n3.w, 0.6), far * 0.85), ta.a); }}");
        match o.s("texture")? {
            Some(t) => {
                tex.push((a.clone(), t.clone()));
                tex.push((n.clone(), format!("{t}:normal")));
                names.push(t);
                code += "        var ta: vec4<f32>; var tn: vec4<f32>; var bump: vec3<f32>;\n";
                if steep {
                    code += &format!("        let sc = 1.0 / {size:?}; let aw = abs(c.wnormal); let side = select(c.wpos.xy, c.wpos.zy, aw.x > aw.z);\n        let wall = smoothstep(0.55, 0.8, max(aw.x, aw.z));\n        {{ {} bump = vec3<f32>(tn.x * 2.0 - 1.0, 0.0, tn.y * 2.0 - 1.0); }}\n        if wall > 0.0 {{ let ga = ta; let gb = bump; let gh = tn.w; {{ {} }} ta = mix(ga, ta, wall); let sb = select(vec3<f32>(tn.x * 2.0 - 1.0, -(tn.y * 2.0 - 1.0), 0.0), vec3<f32>(0.0, -(tn.y * 2.0 - 1.0), tn.x * 2.0 - 1.0), aw.x > aw.z); bump = mix(gb, sb, wall); tn.w = mix(gh, tn.w, wall); }}\n", sample("c.wpos.xz * sc"), sample("vec2<f32>(side.x, -side.y) * sc"));
                } else {
                    code += &format!("        {}\n        bump = vec3<f32>(tn.x * 2.0 - 1.0, 0.0, tn.y * 2.0 - 1.0);\n", sample(&format!("c.wpos.xz / {size:?}")));
                }
                code += &format!("        ta = vec4<f32>(ta.rgb * vec3<f32>({:?}, {:?}, {:?}), ta.a);\n", tint.x, tint.y, tint.z);
            }
            None => {
                let c = color.map_or(tint, |c| c.0.truncate());
                code += &format!("        let ta = vec4<f32>({:?}, {:?}, {:?}, 1.0) * (0.92 + 0.16 * noise2(c.wpos.xz * 1.7)); let tn = vec4<f32>(0.5); let bump = vec3<f32>(0.0);\n", c.x, c.y, c.z);
            }
        }
        code += &format!("        let k = {};\n", if i == 0 { "1.0".to_string() } else { format!("smoothstep(0.38, 0.62, {w} + (tn.w - hgt) * 0.3 * (1.0 - far))") });
        code += &format!("        alb = mix(alb, ta.rgb, k); nm = mix(nm, bump, k); rg = mix(rg, {rough:?}, k); hgt = mix(hgt, tn.w, k);\n    }}\n");
        o.allow(&["color"]);
        o.finish()?;
    }
    code += "    s.albedo = alb * (0.88 + 0.24 * (fbm2(c.wpos.xz * 0.012, 3) + 0.5)); s.rough = rg; s.reflectance = spec; s.ao = mix(1.0, 0.55 + hgt * 0.6, 0.6) ;\n    s.normal = normalize(c.wnormal + nm * mix(1.0, 1.25, vfar));\n    s.ao = min(s.ao, 1.0);\n";
    Ok((code, tex, names))
}

/// Slides vertices toward the next level's surface as they approach the end of this level's range.
const MORPH: &str = "
    let td = length(vec3<f32>(p.x - tcam.x, tcam.y, p.z - tcam.z));
    p.y += mask.x * smoothstep(0.72, 0.96, td / max(mask.y, 0.001));
    mask = vec2<f32>(1.0, 0.5);
";

pub fn load(w: &mut World, lua: &Lua, name: &str, def: LuaTable) -> LuaResult<()> {
    unload(w);
    let what = format!("terrains/{name}");
    let o = Opts::new(Some(def), what.as_str());
    let size = o.f("size", 0.0)?;
    let cells = o.u("cells", 64)?.clamp(8, 128).next_power_of_two();
    let detail = o.f("detail", 1.0)?.clamp(0.1, 64.0);
    let view = o.f("view", 4000.0)?.clamp(cells as f32 * detail, 60_000.0);
    let user = uniforms(o.get("uniforms")?, &what, 16)?;
    let d = decl(&user);
    let functions = gpu::own("functions", &o.text("functions")?);
    let height = gpu::own("height", &o.s("height")?.unwrap_or_default());
    let user_v: Vec<Vec4> = user.iter().map(|u| u.1).collect();
    let check = |src: &str, part: &str| gpu::validate(src).map_err(|e| LuaError::runtime(format!("{what}: shader error in {part}, {e}")));

    // A baked map gives large forms something noise cannot: rivers, fans and ridgelines.
    let (mut map, mut res) = (vec![[0f32; 2]], 0u32);
    if let Some(m) = o.get::<LuaTable>("map")? {
        let mo = Opts::new(Some(m), format!("{what} map"));
        if size <= 0.0 { return err(format!("{what}: `map` needs a finite `size`")); }
        res = mo.u("res", 1024)?.clamp(64, 4096);
        let drops = mo.f("erosion", 0.0)?;
        let mut h: Vec<f32> = match mo.s("image")? {
            Some(f) => {
                let p = crate::script::game_file(w, &f)?;
                let im = image::open(&p).map_err(|e| LuaError::runtime(format!("{f}: {e}")))?.to_luma16();
                let im = image::imageops::resize(&im, res, res, image::imageops::FilterType::CatmullRom);
                let (lo, hi) = (mo.f("min", 0.0)?, mo.f("max", 200.0)?);
                im.pixels().map(|p| lo + (hi - lo) * p[0] as f32 / 65535.0).collect()
            }
            None => {
                let Some(code) = mo.s("height")? else { return err(format!("{what} map: give `height` code or an `image`")) };
                let src = source(&functions, &d, &gpu::own("height", &code));
                check(&src, "map.height")?;
                let step = size / res as f32;
                // One big tile; rows are padded to four samples, so keep the side a multiple of four.
                let side = res.next_multiple_of(4);
                let g = globals([1, side, 0, 0], [size, 0.0, 0.0, 0.0], &user_v);
                let raw = gpu::start(w, &src, "grid", &[Bind::Uniform(&g), Bind::Storage(bytemuck::cast_slice(&[-size * 0.5 + step * 0.5, -size * 0.5 + step * 0.5, step, 0.0])), Bind::Out(side as u64 * side as u64 * 4), Bind::Storage(&[0; 16]), Bind::Storage(&[0; 48])], [side.div_ceil(16), side.div_ceil(8), 1]).and_then(|j| j.wait()).map_err(LuaError::runtime)?;
                res = side;
                bytemuck::cast_slice::<u8, f32>(&raw[0]).to_vec()
            }
        };
        mo.allow(&["min", "max", "height"]);
        let seed = mo.u("seed", 1)?;
        mo.finish()?;
        let flow = if drops > 0.0 { erode(&mut h, res as usize, size / res as f32, (drops * (res * res) as f32) as u32, seed) } else { vec![0.0; h.len()] };
        map = h.into_iter().zip(flow).map(|(h, f)| [h, f]).collect();
    }
    if height.trim().is_empty() && res == 0 { return err(format!("{what}: give `height` (WGSL that sets h from p) or a `map`")); }
    let src = source(&functions, &d, &height);
    check(&src, "height")?;

    // Material
    let mut spec: MatSpec = match (o.get::<LuaTable>("layers")?, o.get::<LuaValue>("material")?) {
        (Some(l), None) => {
            let (code, tex, _) = paint(&l, &what)?;
            let t = lua.create_table()?;
            t.set("surface", code + &o.text("surface")?)?;
            let tt = lua.create_table()?;
            for (k, v) in tex { tt.set(k, v)?; }
            t.set("textures", tt)?;
            assets::material_spec(w, &what, t)?
        }
        (None, Some(LuaValue::Table(t))) => assets::material_spec(w, &what, t)?,
        (None, Some(LuaValue::String(s))) => { let s = s.to_string_lossy(); let t = crate::script::load_def(w, "materials", &s)?; assets::material_spec(w, &format!("materials/{s}"), t)? }
        (None, None) => MatSpec { color: vec4(0.25, 0.3, 0.18, 1.0), rough: 0.95, ..default() },
        _ => return err(format!("{what}: use either `layers` or `material`")),
    };
    o.allow(&["surface"]);
    if spec.uniforms.len() >= mat::MAX_UNIFORMS { return err(format!("{what}: the terrain material can use at most {} uniforms", mat::MAX_UNIFORMS - 1)); }
    let cam_slot = spec.uniforms.len();
    spec.uniforms.push(("tcam".into(), Vec4::ZERO, 3));
    spec.vertex = format!("{MORPH}{}", spec.vertex);
    let material = mat::create(w, &format!("terrain_{name}"), &spec);

    // Vegetation and props
    let mut layers = Vec::new();
    for (i, s) in o.get::<LuaTable>("scatter")?.map(|t| t.sequence_values::<LuaTable>().collect::<LuaResult<Vec<_>>>()).transpose()?.unwrap_or_default().into_iter().enumerate() {
        let sw = format!("{what} scatter {}", i + 1);
        let so = Opts::new(Some(s), sw.as_str());
        let id = so.s("model")?.ok_or_else(|| LuaError::runtime(format!("{sw}: `model` is required")))?;
        let model = assets::model(w, lua, &id, so.get("params")?)?;
        if model.skeleton.is_some() { return err(format!("{sw}: {id} has a skeleton; scatter is for static models")); }
        for p in model.nodes.iter().flat_map(|n| &n.parts) { assets::material(w, lua, &p.mat)?; }
        let radius = so.f("radius", 400.0)?.max(4.0);
        let density = so.f("density", 0.01)?.max(0.0);
        let mut cell = so.f("cell", (radius / 7.0).clamp(12.0, 96.0))?;
        // Keep cells to a size that spawns smoothly.
        while density * cell * cell > 3000.0 { cell *= 0.75; }
        let su = uniforms(so.get("uniforms")?, &sw, 16)?;
        // Rules see the terrain's own values too.
        let mut all = user.clone();
        all.extend(su.into_iter().filter(|u| !user.iter().any(|v| v.0 == u.0)));
        if all.len() > 16 { return err(format!("{sw}: too many uniforms together with the terrain's")); }
        let rule = so.text("rule")?;
        let ssrc = source(&functions, &d, &height).replace("//@SCATTER", &include_str!("shaders/scatter.wgsl").replace("//@UNIFORMS", &decl(&all)).replace("//@RULE", &gpu::own("rule", &rule)));
        gpu::validate(&ssrc).map_err(|e| LuaError::runtime(format!("{sw}: shader error in {e}")))?;
        let count = ((density * cell * cell).round() as u32).max(1);
        let sc = match so.get::<LuaValue>("scale")? { None => vec2(0.85, 1.2), Some(v) => match v.as_number().or(v.as_integer().map(|i| i as f64)) { Some(n) => Vec2::splat(n as f32), None => V2::from_lua(v, lua)?.0 } };
        layers.push(Layer { model, id, count, radius, cell, scale: sc, align: so.f("align", 0.0)?, sink: so.f("sink", 0.02)?, collide: so.flag("collide", false)?, shadows: so.flag("shadows", true)?, src: Arc::new(ssrc), user: all.iter().map(|u| u.1).collect(), seed: so.u("seed", i as u32 + 1)? });
        so.finish()?;
    }
    let collide = o.flag("collide", true)?;
    o.finish()?;
    w.insert_resource(Terrain { size, cells, detail, view, src: Arc::new(src), user: user_v, map: Arc::new(map), map_res: res, material: Some(material), cam_slot, collide, tiles: default(), target: vec![], jobs: vec![], heights: default(), ground: default(), stamps: vec![], clears: vec![], version: 0, dirty: default(), layers, plots: default(), plot_jobs: vec![], material_id: name.into() });
    Ok(())
}

/// Changes the ground: craters, levelled pads and roads. Only the affected tiles are rebuilt.
/// Keeps scatter taller than `tall` metres away from a strip between two points.
pub fn clear(w: &mut World, a: Vec3, b: Vec3, radius: f32, tall: f32) -> Result<(), String> {
    let Some(mut t) = w.remove_resource::<Terrain>() else { return Err("there is no terrain".into()) };
    t.clears.push((a.xz(), b.xz(), radius, tall));
    t.version += 1;
    drop_plots(w, &mut t, a.xz().min(b.xz()) - radius, a.xz().max(b.xz()) + radius);
    w.insert_resource(t);
    Ok(())
}

/// Removes scatter in an area; it grows back under the current rules.
fn drop_plots(w: &mut World, t: &mut Terrain, lo: Vec2, hi: Vec2) {
    let hit = |o: Vec2, s: f32| o.cmplt(hi).all() && (o + s).cmpgt(lo).all();
    let plots: Vec<(usize, i32, i32)> = t.plots.keys().filter(|k| { let c = t.layers[k.0].cell; hit(vec2(k.1 as f32, k.2 as f32) * c, c) }).copied().collect();
    for k in plots { if let Some(Some(c)) = t.plots.get(&k) { let r = c.root; w.despawn(r); t.plots.remove(&k); } }
}

pub fn stamp(w: &mut World, a: Vec3, b: Vec3, radius: f32, soft: f32, crater: Option<f32>) -> Result<(), String> {
    let Some(mut t) = w.remove_resource::<Terrain>() else { return Err("there is no terrain".into()) };
    t.stamps.push(Stamp { a: a.extend(0.0).to_array(), b: b.extend(0.0).to_array(), k: [radius, soft, if crater.is_some() { 0.0 } else { 1.0 }, crater.unwrap_or(0.0)] });
    t.version += 1;
    let r = radius * 1.6 + soft + t.detail * 2.0;
    let (lo, hi) = (vec2(a.x.min(b.x), a.z.min(b.z)) - r, vec2(a.x.max(b.x), a.z.max(b.z)) + r);
    let hit = |o: Vec2, s: f32| o.cmplt(hi).all() && (o + s).cmpgt(lo).all();
    let tiles: Vec<Key> = t.tiles.keys().filter(|k| hit(t.origin(**k), t.tile_size(k.0))).copied().collect();
    t.dirty.extend(tiles);
    let s = t.tile_size(0);
    t.heights.retain(|k, _| !hit(vec2(k.0 as f32, k.1 as f32) * s, s));
    let g: Vec<(i32, i32)> = t.ground.keys().filter(|k| hit(vec2(k.0 as f32, k.1 as f32) * s, s)).copied().collect();
    for k in g { w.despawn(t.ground.remove(&k).unwrap()); }
    drop_plots(w, &mut t, lo, hi);
    w.insert_resource(t);
    Ok(())
}

/// Numbers for `inspect`.
pub fn stats(w: &World) -> Option<String> {
    let t = w.get_resource::<Terrain>()?;
    let mut per: HashMap<&str, usize> = HashMap::new();
    for (k, c) in &t.plots { if let Some(c) = c { *per.entry(t.layers[k.0].id.as_str()).or_default() += c.items.len(); } }
    let mut v: Vec<_> = per.into_iter().collect();
    v.sort();
    Some(format!("terrain {}: {} tiles, {} triangles, {} height tiles cached; scatter: {}", t.material_id, t.tiles.len(), t.tiles.len() as u32 * t.cells * t.cells * 2, t.heights.len(), if v.is_empty() { "none".into() } else { v.iter().map(|(k, n)| format!("{n} {k}")).collect::<Vec<_>>().join(", ") }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn erosion_carves_without_breaking() {
        let n = 128;
        let mut h: Vec<f32> = (0..n * n).map(|i| { let p = vec3((i % n) as f32, (i / n) as f32, 0.0) * 0.03; ugeo::noise::fbm(p, 5, 0.5, 2.0, 1) * 40.0 + 40.0 }).collect();
        let before = h.clone();
        let flow = erode(&mut h, n, 4.0, 30_000, 1);
        let (lo, hi) = before.iter().fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
        let (l2, h2) = h.iter().fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
        assert!(l2 > lo - 8.0 && h2 < hi + 3.0, "{lo}..{hi} became {l2}..{h2}");
        // No needles: every point stays close to its neighbours.
        let spike = (n + 1..n * n - n - 1).filter(|i| i % n > 0 && i % n < n - 1).map(|i| (h[i] - (h[i - 1] + h[i + 1] + h[i - n] + h[i + n]) / 4.0).abs()).fold(0.0, f32::max);
        assert!(spike < 6.0, "spike of {spike} m");
        let moved = h.iter().zip(&before).map(|(a, b)| (a - b).abs()).sum::<f32>() / (n * n) as f32;
        assert!(moved > 0.05, "moved {moved}");
        assert!(flow.iter().all(|f| (0.0..=1.0).contains(f)) && flow.iter().any(|f| *f > 0.5));
    }
}
