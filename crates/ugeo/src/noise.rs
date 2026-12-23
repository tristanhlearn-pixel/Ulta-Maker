//! Deterministic noise. Every function returns roughly [-1, 1] unless noted.
use glam::*;

#[inline]
fn hash(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    let mut h = seed ^ 0x9E37_79B9;
    for v in [x as u32, y as u32, z as u32] {
        h ^= v.wrapping_mul(0xCC9E_2D51).rotate_left(15).wrapping_mul(0x1B87_3593);
        h = h.rotate_left(13).wrapping_mul(5).wrapping_add(0xE654_6B64);
    }
    h ^= h >> 16;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^ (h >> 16)
}

/// Uniform random in [0, 1) for an integer lattice point.
#[inline]
pub fn hash01(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    (hash(x, y, z, seed) >> 8) as f32 / (1u32 << 24) as f32
}

#[inline]
fn grad(h: u32, d: Vec3) -> f32 {
    // Twelve cube-edge directions.
    let (u, v) = match h % 12 {
        0 => (d.x, d.y),
        1 => (-d.x, d.y),
        2 => (d.x, -d.y),
        3 => (-d.x, -d.y),
        4 => (d.x, d.z),
        5 => (-d.x, d.z),
        6 => (d.x, -d.z),
        7 => (-d.x, -d.z),
        8 => (d.y, d.z),
        9 => (-d.y, d.z),
        10 => (d.y, -d.z),
        _ => (-d.y, -d.z),
    };
    u + v
}

/// Gradient (Perlin) noise.
pub fn perlin(p: Vec3, seed: u32) -> f32 {
    let i = p.floor();
    let f = p - i;
    let (x, y, z) = (i.x as i32, i.y as i32, i.z as i32);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let g = |dx: i32, dy: i32, dz: i32| grad(hash(x.wrapping_add(dx), y.wrapping_add(dy), z.wrapping_add(dz), seed), f - vec3(dx as f32, dy as f32, dz as f32));
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x0 = l(l(g(0, 0, 0), g(1, 0, 0), u.x), l(g(0, 1, 0), g(1, 1, 0), u.x), u.y);
    let x1 = l(l(g(0, 0, 1), g(1, 0, 1), u.x), l(g(0, 1, 1), g(1, 1, 1), u.x), u.y);
    l(x0, x1, u.z)
}

/// Fractal sum of Perlin octaves.
pub fn fbm(mut p: Vec3, octaves: u32, gain: f32, lacunarity: f32, seed: u32) -> f32 {
    let (mut a, mut sum, mut norm) = (1.0, 0.0, 0.0);
    for o in 0..octaves.clamp(1, 16) {
        sum += a * perlin(p, seed.wrapping_add(o * 101));
        norm += a;
        a *= gain;
        p *= lacunarity;
    }
    sum / norm
}

/// Ridged multifractal: sharp crests, range about [0, 1].
pub fn ridged(mut p: Vec3, octaves: u32, gain: f32, lacunarity: f32, seed: u32) -> f32 {
    let (mut a, mut sum, mut norm, mut prev) = (1.0, 0.0, 0.0, 1.0);
    for o in 0..octaves.clamp(1, 16) {
        let n = 1.0 - perlin(p, seed.wrapping_add(o * 101)).abs();
        let n = n * n;
        sum += a * n * prev;
        norm += a;
        prev = n;
        a *= gain;
        p *= lacunarity;
    }
    sum / norm
}

/// Cellular noise: distance to nearest point, distance to second nearest, and a random id per cell.
pub fn worley(p: Vec3, seed: u32) -> (f32, f32, f32) {
    let i = p.floor();
    let (x, y, z) = (i.x as i32, i.y as i32, i.z as i32);
    let (mut f1, mut f2, mut id) = (f32::INFINITY, f32::INFINITY, 0.0);
    for dx in -1..=1 {
        for dy in -1..=1 {
            for dz in -1..=1 {
                let (cx, cy, cz) = (x.wrapping_add(dx), y.wrapping_add(dy), z.wrapping_add(dz));
                let q = i + vec3(dx as f32, dy as f32, dz as f32) + vec3(hash01(cx, cy, cz, seed), hash01(cx, cy, cz, seed ^ 0x55), hash01(cx, cy, cz, seed ^ 0xAA));
                let d = q.distance_squared(p);
                if d < f1 {
                    f2 = f1;
                    f1 = d;
                    id = hash01(cx, cy, cz, seed ^ 0xFF);
                } else if d < f2 {
                    f2 = d;
                }
            }
        }
    }
    (f1.sqrt(), f2.sqrt(), id)
}

/// Divergence-free vector noise, for swirling displacement.
pub fn curl(p: Vec3, seed: u32) -> Vec3 {
    let e = 1e-2;
    let f = |q: Vec3| vec3(perlin(q, seed), perlin(q, seed ^ 0x1234), perlin(q, seed ^ 0x9876));
    let dx = (f(p + Vec3::X * e) - f(p - Vec3::X * e)) / (2.0 * e);
    let dy = (f(p + Vec3::Y * e) - f(p - Vec3::Y * e)) / (2.0 * e);
    let dz = (f(p + Vec3::Z * e) - f(p - Vec3::Z * e)) / (2.0 * e);
    vec3(dy.z - dz.y, dz.x - dx.z, dx.y - dy.x)
}

/// Small deterministic generator for modelling code.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }
    pub fn u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 32) as u32
    }
    pub fn f32(&mut self) -> f32 {
        (self.u32() >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f32()
    }
    pub fn dir(&mut self) -> Vec3 {
        let z = self.range(-1.0, 1.0);
        let a = self.range(0.0, std::f32::consts::TAU);
        let r = (1.0 - z * z).max(0.0).sqrt();
        vec3(r * a.cos(), z, r * a.sin())
    }
}
