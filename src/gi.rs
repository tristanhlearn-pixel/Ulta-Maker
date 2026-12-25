//! Baked global illumination. A path tracer follows light through the level's fixed geometry and
//! stores what arrives at a grid of points (for soft bounced light) and in cubemaps (for
//! reflections). Results are cached beside the game, so players never wait for them.
use crate::env::{self, EnvState};
use crate::script::{Game, Owned, assets::{Assets_, material}, opts::plain, world_api::{ModelRef, Slot, world_tf}};
use avian3d::prelude::RigidBody;
use bevy::light::{IrradianceVolume, LightProbe};
use bevy::math::Affine3A;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use rayon::prelude::*;
use std::hash::{Hash, Hasher};
use ugeo::{Bvh, Geo, noise::Rng};

#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub center: Vec3,
    pub size: Vec3,
    pub cell: f32,
}

pub struct Settings {
    /// Names the cache file, so a new bake replaces this scene's old one.
    pub scene: String,
    pub volumes: Vec<Area>,
    pub probes: Vec<Area>,
    pub samples: u32,
    pub bounces: u32,
    pub probe_size: u32,
    pub boost: f32,
}

#[derive(Clone, Copy)]
pub struct Surface {
    /// Stands for the material as written.
    pub key: u64,
    pub albedo: Vec3,
    pub glow: Vec3,
}

pub struct Lamp {
    pub pos: Vec3,
    pub dir: Vec3,
    /// Radiance a white surface one metre away would reflect.
    pub power: Vec3,
    pub range: f32,
    /// Cosines of the outer and inner cone; -1 for omnidirectional.
    pub cone: Vec2,
}

struct Scene {
    bvh: Bvh,
    surf: Vec<Surface>,
    lamps: Vec<Lamp>,
    sun: Vec3,
    sun_dir: Vec3,
    sky: Vec<Vec3>,
    sky_n: usize,
    ambient: Vec3,
}

/// Reflected radiance of a white surface under illuminance 1.0 in script units, where 1.0 is screen white.
pub fn unit() -> f32 {
    env::SUN_LUX / (std::f32::consts::PI * env::white())
}

/// One lamp for a surface point, chosen by how much it could contribute, which keeps levels with many
/// lamps fast: the way to it, and its light corrected for the choice.
pub fn pick_lamp(lamps: &[Lamp], p: Vec3, n: Vec3, rng: &mut Rng) -> Option<(Vec3, Vec3)> {
    let mut total = 0.0;
    let mut pick: Option<(&Lamp, Vec3, f32)> = None;
    for l in lamps {
        let to = l.pos - p;
        let d2 = to.length_squared().max(0.01);
        if d2 > l.range * l.range { continue; }
        let w = to / d2.sqrt();
        let c = n.dot(w);
        if c <= 0.0 { continue; }
        let cone = if l.cone.x <= -1.0 { 1.0 } else { ((-w.dot(l.dir) - l.cone.x) / (l.cone.y - l.cone.x).max(1e-4)).clamp(0.0, 1.0).powi(2) };
        let window = (1.0 - (d2 / (l.range * l.range)).powi(2)).max(0.0).powi(2);
        let e = l.power * (c * cone * window / d2);
        let k = e.max_element();
        if k <= 0.0 { continue; }
        total += k;
        if rng.f32() * total < k { pick = Some((l, e, k)); }
    }
    pick.map(|(l, e, k)| (l.pos - p, e * (total / k)))
}

impl Scene {
    fn sky(&self, d: Vec3) -> Vec3 {
        if self.sky.is_empty() {
            return self.ambient;
        }
        crate::ibl::lookup(&self.sky, self.sky_n, vec3(d.x, d.y, -d.z)) * self.ambient
    }

    /// Light reaching a surface point directly, as reflected radiance of a white surface.
    fn direct(&self, p: Vec3, n: Vec3, rng: &mut Rng) -> Vec3 {
        let mut out = Vec3::ZERO;
        let c = n.dot(self.sun_dir);
        if c > 0.0 && self.sun.max_element() > 0.0 && !self.bvh.occluded(p, self.sun_dir, 2000.0) {
            out += self.sun * c;
        }
        if let Some((to, e)) = pick_lamp(&self.lamps, p, n, rng) {
            let d = to.length();
            if !self.bvh.occluded(p, to / d, d - 0.02) { out += e; }
        }
        out
    }

    /// Radiance arriving along a ray. Also reports whether the first thing hit was seen from behind.
    fn trace(&self, mut o: Vec3, mut d: Vec3, bounces: u32, rng: &mut Rng) -> (Vec3, bool, f32) {
        let (mut sum, mut through) = (Vec3::ZERO, Vec3::ONE);
        let (mut behind, mut first) = (false, f32::INFINITY);
        for b in 0..=bounces {
            let Some(h) = self.bvh.raycast(o, d, 2000.0) else { sum += through * self.sky(d); break };
            if b == 0 { first = h.t; }
            if h.normal.dot(d) > 0.0 {
                if b == 0 { behind = true; }
                break;
            }
            let s = self.surf[h.tri as usize];
            let p = o + d * h.t + h.normal * 0.004;
            sum += through * s.glow.min(Vec3::splat(12.0));
            sum += through * s.albedo * self.direct(p, h.normal, rng);
            through *= s.albedo;
            if through.max_element() < 0.02 { break; }
            o = p;
            d = (h.normal * 1.0001 + rng.dir()).normalize_or(h.normal);
        }
        (sum, behind, first)
    }
}

/// How a material looks to light, and whether light passes through it.
pub fn look_of(w: &mut World, lua: &mlua::Lua, id: &str) -> Result<(Surface, bool), String> {
    material(w, lua, id).map_err(|e| plain(&e))?;
    let s = &w.resource::<Assets_>().mat_specs[id];
    let clear = s.blend != crate::mat::Blend::Opaque && s.blend != crate::mat::Blend::Clip || s.transmission > 0.3;
    let key = crate::gpu::hash((s.maps.id, [s.color.x, s.color.y, s.color.z, s.metal, s.average.x, s.average.y, s.average.z, s.emissive.x, s.emissive.y, s.emissive.z].map(f32::to_bits)));
    Ok((Surface { key, albedo: (s.color.truncate() * s.maps.average * s.average).clamp(Vec3::ZERO, Vec3::splat(0.9)) * (1.0 - s.metal * 0.5), glow: s.emissive }, clear))
}

/// Everything that shapes the light, and a number for each object and lamp that changes when it does.
fn collect(w: &mut World, lo: Vec3, hi: Vec3) -> Result<(Geo, Vec<Surface>, Vec<Lamp>, Vec<u64>), String> {
    let lua = w.non_send::<crate::script::Vm>().lua.clone();
    let mut roots: Vec<(Entity, std::sync::Arc<crate::script::assets::Model>)> = w.query::<(Entity, &ModelRef)>().iter(w).map(|(e, m)| (e, m.model.clone())).collect();
    roots.sort_by_key(|r| r.0);
    let (mut all, mut surf) = (Geo::new(), Vec::new());
    let mut keys = Vec::new();
    for (e, m) in roots {
        // Only what stays put may leave a permanent mark on the lighting.
        let mut x = Some(e);
        let mut fixed = true;
        while let Some(k) = x {
            fixed &= w.get::<RigidBody>(k).is_none_or(|b| *b == RigidBody::Static) && w.get::<Movable>(k).is_none() && w.get::<Visibility>(k) != Some(&Visibility::Hidden) && w.get::<env::MainCamera>(k).is_none();
            x = w.get::<ChildOf>(k).map(|c| c.parent());
        }
        if !fixed || m.skeleton.is_some() { continue; }
        // Material names as shown now, including swaps.
        let mut swap: std::collections::HashMap<String, String> = Default::default();
        let mut stack = vec![e];
        while let Some(k) = stack.pop() {
            if let (Some(s), Some(u)) = (w.get::<Slot>(k), w.get::<crate::script::world_api::Shown>(k)) { swap.insert(s.0.clone(), u.0.clone()); }
            if let Some(c) = w.get::<Children>(k) { stack.extend(c.iter()); }
        }
        let tf = world_tf(w, e);
        // Light does not need hero detail.
        let mut g = if m.geo.tri_count() > 1500 { m.geo.simplify(0.25, 0.02, false) } else { (*m.geo).clone() };
        g.transform(tf);
        let (a, b) = g.bounds();
        if a.cmpgt(hi).any() || b.cmplt(lo).any() { continue; }
        let mut looks = Vec::new();
        for name in &g.mats {
            let id = swap.get(name).cloned().unwrap_or(name.clone());
            looks.push(look_of(w, &lua, &id)?);
        }
        let base = all.pos.len() as u32;
        let first = surf.len();
        all.pos.extend(&g.pos);
        for t in 0..g.tri_count() {
            let (s, clear) = looks[g.tri_mat[t] as usize];
            if clear { continue; }
            let v = [0, 1, 2].map(|k| g.idx[t * 3 + k]);
            all.idx.extend(v.map(|i| i + base));
            let c = (g.col[v[0] as usize] + g.col[v[1] as usize] + g.col[v[2] as usize]).truncate() / 3.0;
            surf.push(Surface { key: crate::gpu::hash((s.key, (c * 64.0).round().as_ivec3())), albedo: s.albedo * c.min(Vec3::ONE), glow: s.glow * c });
        }
        // Rounded, and made from definitions instead of drawn textures, so that other processors and
        // graphics cards come to the same key and can use light that was baked elsewhere.
        let mut h = std::hash::DefaultHasher::new();
        g.pos.iter().for_each(|p| (p * 256.0).round().as_ivec3().hash(&mut h));
        surf[first..].iter().for_each(|s: &Surface| s.key.hash(&mut h));
        keys.push(h.finish());
    }
    let fixed = |w: &World, e: Entity| { let mut x = Some(e); while let Some(k) = x { if w.get::<Movable>(k).is_some() || w.get::<env::MainCamera>(k).is_some() { return false; } x = w.get::<ChildOf>(k).map(|c| c.parent()); } true };
    let lamps = lamps(w, fixed);
    for l in &lamps {
        let mut h = std::hash::DefaultHasher::new();
        ((l.pos * 64.0).round().as_ivec3(), (l.power * 64.0).round().as_ivec3(), (l.dir * 64.0).round().as_ivec3(), (l.cone * 256.0).round().as_ivec2()).hash(&mut h);
        keys.push(h.finish());
    }
    Ok((all, surf, lamps, keys))
}

/// The lamps for which `fixed` holds.
pub fn lamps(w: &mut World, fixed: impl Fn(&World, Entity) -> bool) -> Vec<Lamp> {
    let u = unit() / env::LIGHT_LUMENS;
    let col = |c: Color| { let c = c.to_linear(); vec3(c.red, c.green, c.blue) };
    let mut lamps = Vec::new();
    let pts: Vec<(Entity, PointLight)> = w.query::<(Entity, &PointLight)>().iter(w).map(|x| (x.0, x.1.clone())).collect();
    for (e, l) in pts { if fixed(w, e) { lamps.push(Lamp { pos: world_tf(w, e).translation.into(), dir: Vec3::NEG_Y, power: col(l.color) * l.intensity * u, range: l.range, cone: Vec2::splat(-1.0) }); } }
    let spots: Vec<(Entity, SpotLight)> = w.query::<(Entity, &SpotLight)>().iter(w).map(|x| (x.0, x.1.clone())).collect();
    for (e, l) in spots { if fixed(w, e) { let t: Affine3A = world_tf(w, e); lamps.push(Lamp { pos: t.translation.into(), dir: t.transform_vector3(Vec3::NEG_Z).normalize(), power: col(l.color) * l.intensity * u, range: l.range, cone: vec2(l.outer_angle.cos(), l.inner_angle.cos()) }); } }
    let rects: Vec<(Entity, RectLight)> = w.query::<(Entity, &RectLight)>().iter(w).map(|x| (x.0, x.1.clone())).collect();
    for (e, l) in rects { if fixed(w, e) { let t: Affine3A = world_tf(w, e); lamps.push(Lamp { pos: t.translation.into(), dir: t.transform_vector3(Vec3::NEG_Z).normalize(), power: col(l.color) * l.intensity * u, range: l.range, cone: vec2(0.0, 0.9) }); } }
    lamps
}

/// Objects that will move or change, so must not be baked in.
#[derive(Component)]
pub struct Movable;

fn half4(c: Vec3) -> [u8; 8] {
    let h = |v: f32| crate::ibl::half(v).to_le_bytes();
    let (r, g, b, a) = (h(c.x), h(c.y), h(c.z), h(1.0));
    [r[0], r[1], g[0], g[1], b[0], b[1], a[0], a[1]]
}

fn bake_volume(s: &Scene, a: &Area, samples: u32, bounces: u32) -> (UVec3, Vec<u8>) {
    let n = (a.size / a.cell).round().max(Vec3::ONE).as_uvec3();
    let count = (n.x * n.y * n.z) as usize;
    let lo = a.center - a.size * 0.5;
    let step = a.size / n.as_vec3();
    const AXES: [Vec3; 6] = [Vec3::NEG_X, Vec3::X, Vec3::NEG_Y, Vec3::Y, Vec3::NEG_Z, Vec3::Z];
    let mut cells: Vec<([Vec3; 6], bool)> = (0..count)
        .into_par_iter()
        .map(|i| {
            let i = i as u32;
            let p = lo + (uvec3(i % n.x, i / n.x % n.y, i / n.x / n.y).as_vec3() + 0.5) * step;
            let mut rng = Rng::new(i as u64 * 7919 + 1);
            let (mut sum, mut weight, mut back) = ([Vec3::ZERO; 6], [0f32; 6], 0);
            for k in 0..samples {
                // Spherical Fibonacci, rotated per cell: even coverage without visible structure.
                let z = 1.0 - (2.0 * k as f32 + 1.0) / samples as f32;
                let t = k as f32 * 2.399_963_2 + i as f32 * 1.7;
                let r = (1.0 - z * z).sqrt();
                let d = vec3(r * t.cos(), z, r * t.sin());
                let (l, b, _) = s.trace(p, d, bounces, &mut rng);
                back += b as u32;
                // Fireflies would show as blotches at this resolution.
                let l = l.min(Vec3::splat(8.0));
                for (f, ax) in AXES.iter().enumerate() { let w = d.dot(*ax).max(0.0); sum[f] += l * w; weight[f] += w; }
            }
            let mut out = [Vec3::ZERO; 6];
            for f in 0..6 { out[f] = sum[f] / weight[f].max(1e-4); }
            (out, back * 4 > samples)
        })
        .collect();
    // Points inside walls hold no useful light; copy it from open neighbours so it cannot bleed.
    for _ in 0..4 {
        let old = cells.clone();
        for i in 0..count {
            if !old[i].1 { continue; }
            let c = uvec3(i as u32 % n.x, i as u32 / n.x % n.y, i as u32 / n.x / n.y).as_ivec3();
            let (mut acc, mut k) = ([Vec3::ZERO; 6], 0.0);
            for d in [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z] {
                let q = c + d;
                if q.cmplt(IVec3::ZERO).any() || q.cmpge(n.as_ivec3()).any() { continue; }
                let j = (q.x + q.y * n.x as i32 + q.z * (n.x * n.y) as i32) as usize;
                if !old[j].1 { for f in 0..6 { acc[f] += old[j].0[f]; } k += 1.0; }
            }
            if k > 0.0 { for f in 0..6 { cells[i].0[f] = acc[f] / k; } cells[i].1 = false; }
        }
    }
    // Light in open air varies smoothly, so averaging with open neighbours removes sampling noise.
    let old = cells.clone();
    for i in 0..count {
        let c = uvec3(i as u32 % n.x, i as u32 / n.x % n.y, i as u32 / n.x / n.y).as_ivec3();
        let (mut acc, mut k) = (old[i].0.map(|v| v * 2.0), 2.0);
        for d in [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z] {
            let q = c + d;
            if q.cmplt(IVec3::ZERO).any() || q.cmpge(n.as_ivec3()).any() { continue; }
            let (a, b) = (lo + (c.as_vec3() + 0.5) * step, d.as_vec3() * step);
            // Never average through a wall.
            if s.bvh.occluded(a, b.normalize(), b.length()) || s.bvh.occluded(a + b, -b.normalize(), b.length()) { continue; }
            let j = (q.x + q.y * n.x as i32 + q.z * (n.x * n.y) as i32) as usize;
            for f in 0..6 { acc[f] += old[j].0[f]; }
            k += 1.0;
        }
        cells[i].0 = acc.map(|v| v / k);
    }
    let dim = uvec3(n.x, n.y * 2, n.z * 3);
    let mut data = vec![0u8; (dim.x * dim.y * dim.z) as usize * 8];
    for i in 0..count {
        let (x, y, z) = (i as u32 % n.x, i as u32 / n.x % n.y, i as u32 / n.x / n.y);
        for f in 0..6u32 {
            // Negative directions go in the upper half. The renderer's notes say the reverse, but this
            // is what its shader reads.
            let (t, p) = (y + (1 - (f & 1)) * n.y, z + f / 2 * n.z);
            let o = ((x + dim.x * (t + dim.y * p)) * 8) as usize;
            data[o..o + 8].copy_from_slice(&half4(cells[i].0[f as usize]));
        }
    }
    (dim, data)
}

fn bake_probe(s: &Scene, a: &Area, n: usize, samples: u32) -> Vec<u8> {
    (0..6 * n * n)
        .into_par_iter()
        .flat_map_iter(|i| {
            let mut rng = Rng::new(i as u64 * 104_729 + 3);
            let mut c = Vec3::ZERO;
            for _ in 0..samples {
                let t = |k: usize, j: f32| (k as f32 + j) / n as f32 * 2.0 - 1.0;
                let d = crate::ibl::dir(i / (n * n), t(i % n, rng.f32()), t(i / n % n, rng.f32()));
                c += s.trace(a.center, vec3(d.x, d.y, -d.z), 2, &mut rng).0.min(Vec3::splat(24.0));
            }
            half4(c / samples as f32)
        })
        .collect()
}

/// Set in exported games, whose files are final.
pub static FINISHED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Light of the last scenes, still on the graphics card. A scene that starts over has it from the first
/// frame; otherwise everything would be drawn without it for a moment, with shaders of their own.
#[derive(Resource, Default)]
struct Kept(Vec<(u64, Vec<Handle<Image>>)>);

pub fn bake(w: &mut World, s: &Settings) -> Result<String, String> {
    let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for a in s.volumes.iter().chain(&s.probes) { lo = lo.min(a.center - a.size * 0.5); hi = hi.max(a.center + a.size * 0.5); }
    // Surroundings matter too: they block the sky and bounce light in.
    let (geo, surf, lamps, mut keys) = collect(w, lo - 60.0, hi + 60.0)?;
    // The order depends on what was loaded before.
    keys.sort();
    let e = w.resource::<EnvState>().env.under_clouds();
    let mut h = std::hash::DefaultHasher::new();
    keys.hash(&mut h);
    format!("{:?}", (((e.sun_dir() * 256.0).round().as_ivec3(), e.sun_color, e.sunlight(255.0), e.top, e.horizon, e.ground, e.cloud_cover), (&e.sky, &e.sky_code, e.ambient), (s.samples, s.bounces, s.probe_size, &s.volumes, &s.probes))).hash(&mut h);
    5u32.hash(&mut h); // format version
    if let Some(p) = &e.photo { format!("{:?}", (&p.path, p.turn, p.bright, p.image.size)).hash(&mut h); }
    let key = h.finish();
    let dir = w.resource::<Game>().dir.join("baked");
    // Exactly `<scene>-<16 hex digits>.bin`, which only this function writes.
    let ours = |n: &str| n.strip_prefix(&format!("{}-", s.scene)).and_then(|r| r.strip_suffix(".bin")).is_some_and(|h| h.len() == 16 && h.chars().all(|c| c.is_ascii_hexdigit()));
    let have = || std::fs::read_dir(&dir).into_iter().flatten().flatten().filter(|f| ours(&f.file_name().to_string_lossy())).map(|f| f.path()).collect::<Vec<_>>();
    let mut file = dir.join(format!("{}-{key:016x}.bin", s.scene));
    // An exported game cannot have changed since its light was baked.
    if FINISHED.load(std::sync::atomic::Ordering::Relaxed) && !file.is_file() && let Some(f) = have().into_iter().max_by_key(|f| f.metadata().and_then(|m| m.modified()).ok()) { file = f; }
    let start = std::time::Instant::now();
    let (tris, lights) = (geo.tri_count(), lamps.len());
    let kept = w.get_resource_or_init::<Kept>().0.iter().find(|k| k.0 == key && file.is_file()).map(|k| k.1.clone());
    let blob = match std::fs::read(&file) {
        _ if kept.is_some() => vec![],
        Ok(b) => b,
        Err(_) => {
            // Painted skies are baked on the GPU; reuse those pixels as the light coming from outside.
            let (sky, sky_n) = match &e.sky {
                env::SkyKind::Color(c) => (vec![*c; 6], 1),
                _ => env::sky_pixels(w, &env::Env { stars: 0.0, ..e.clone() }, 64)?,
            };
            let sc = Scene { bvh: Bvh::new(&geo), surf, lamps, sun: e.sun_color * e.sunlight(255.0) * unit(), sun_dir: e.sun_dir(), sky, sky_n, ambient: Vec3::splat(1.0) };
            let mut b = Vec::new();
            for a in &s.volumes { let (d, v) = bake_volume(&sc, a, s.samples, s.bounces); b.extend([d.x, d.y, d.z].iter().flat_map(|x| x.to_le_bytes())); b.extend(v); }
            for a in &s.probes { b.extend(bake_probe(&sc, a, s.probe_size as usize, (s.samples / 4).max(8))); }
            let _ = std::fs::create_dir_all(&dir);
            for f in have() { let _ = std::fs::remove_file(f); }
            std::fs::write(&file, &b).map_err(|e| format!("could not save the bake: {e}"))?;
            b
        }
    };
    let old: Vec<Entity> = w.query_filtered::<Entity, With<LightProbe>>().iter(w).collect();
    old.into_iter().for_each(|e| { w.despawn(e); });
    let mut o = 0;
    let mut used = Vec::new();
    let mut old = kept.into_iter().flatten();
    for a in &s.volumes {
        if let Some(h) = old.next() { used.push(h.clone()); volume(w, s, a, h); continue; }
        let r = |k: usize| u32::from_le_bytes(blob[o + k * 4..o + k * 4 + 4].try_into().unwrap());
        let d = uvec3(r(0), r(1), r(2));
        o += 12;
        let len = (d.x * d.y * d.z * 8) as usize;
        let mut im = Image::new(Extent3d { width: d.x, height: d.y, depth_or_array_layers: d.z }, TextureDimension::D3, blob[o..o + len].to_vec(), TextureFormat::Rgba16Float, bevy::asset::RenderAssetUsages::RENDER_WORLD);
        im.sampler = bevy::image::ImageSampler::linear();
        o += len;
        let h = w.resource_mut::<Assets<Image>>().add(im);
        used.push(h.clone());
        volume(w, s, a, h);
    }
    let n = s.probe_size as usize;
    for a in &s.probes {
        if let (Some(d), Some(p)) = (old.next(), old.next()) { used.extend([d.clone(), p.clone()]); probe(w, s, a, d, p); continue; }
        let len = 6 * n * n * 8;
        let (diffuse, specular) = crate::ibl::filter(&blob[o..o + len], n);
        o += len;
        let mut im = w.resource_mut::<Assets<Image>>();
        let (d, p) = (im.add(diffuse), im.add(specular));
        used.extend([d.clone(), p.clone()]);
        probe(w, s, a, d, p);
    }
    let mut k = w.resource_mut::<Kept>();
    k.0.retain(|x| x.0 != key);
    k.0.push((key, used));
    if k.0.len() > 2 { k.0.remove(0); }
    Ok(format!("{tris} triangles, {lights} lights, {} volumes, {} probes in {:.1}s", s.volumes.len(), s.probes.len(), start.elapsed().as_secs_f32()))
}

fn volume(w: &mut World, s: &Settings, a: &Area, voxels: Handle<Image>) {
    w.spawn((Owned, Name::new("bounced light"), LightProbe { falloff: Vec3::splat(0.04), ..default() }, IrradianceVolume { voxels, intensity: env::white() * s.boost, ..default() }, Transform::from_translation(a.center).with_scale(a.size)));
}

fn probe(w: &mut World, s: &Settings, a: &Area, diffuse_map: Handle<Image>, specular_map: Handle<Image>) {
    w.spawn((Owned, Name::new("reflection probe"), LightProbe { falloff: Vec3::splat(0.12), ..default() }, EnvironmentMapLight { diffuse_map, specular_map, intensity: env::white() * s.boost, ..default() }, Transform::from_translation(a.center).with_scale(a.size)));
}
