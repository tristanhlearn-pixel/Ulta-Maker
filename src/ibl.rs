//! Prefilters a sky cubemap for image-based lighting. Doing this once per sky change, instead of
//! every frame, removes a constant GPU cost from every game with a static sky.
use bevy::asset::RenderAssetUsages;
use bevy::math::*;
use bevy::prelude::Image;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension};
use rayon::prelude::*;

/// Six square faces of linear radiance.
#[derive(Clone)]
struct Cube {
    n: usize,
    px: Vec<Vec3>,
}

/// Direction through a texel, in the cubemap's own left-handed space.
pub fn dir(face: usize, u: f32, v: f32) -> Vec3 {
    match face {
        0 => vec3(1.0, -v, -u),
        1 => vec3(-1.0, -v, u),
        2 => vec3(u, 1.0, v),
        3 => vec3(u, -1.0, -v),
        4 => vec3(u, -v, 1.0),
        _ => vec3(-u, -v, -1.0),
    }
    .normalize()
}

impl Cube {
    fn half(&self) -> Cube {
        let n = self.n / 2;
        let px = (0..6 * n * n)
            .map(|i| {
                let (f, y, x) = (i / (n * n), i / n % n, i % n);
                let at = |dx, dy| self.px[(f * self.n + y * 2 + dy) * self.n + x * 2 + dx];
                (at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) * 0.25
            })
            .collect();
        Cube { n, px }
    }

    fn sample(&self, d: Vec3) -> Vec3 {
        sample(&self.px, self.n, d)
    }
}

fn sample(px: &[Vec3], size: usize, d: Vec3) -> Vec3 {
    {
        let a = d.abs();
        let (f, u, v) = if a.x >= a.y && a.x >= a.z {
            if d.x > 0.0 { (0, -d.z / a.x, -d.y / a.x) } else { (1, d.z / a.x, -d.y / a.x) }
        } else if a.y >= a.z {
            if d.y > 0.0 { (2, d.x / a.y, d.z / a.y) } else { (3, d.x / a.y, -d.z / a.y) }
        } else if d.z > 0.0 {
            (4, d.x / a.z, -d.y / a.z)
        } else {
            (5, -d.x / a.z, -d.y / a.z)
        };
        let n = size as f32;
        let (x, y) = (((u * 0.5 + 0.5) * n - 0.5).clamp(0.0, n - 1.0), ((v * 0.5 + 0.5) * n - 0.5).clamp(0.0, n - 1.0));
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(size - 1), (y0 + 1).min(size - 1));
        let at = |x: usize, y: usize| px[(f * size + y) * size + x];
        at(x0, y0).lerp(at(x1, y0), x.fract()).lerp(at(x0, y1).lerp(at(x1, y1), x.fract()), y.fract())
    }
}

/// Reads a cube of `n`² faces in the cubemap's own space.
pub fn lookup(px: &[Vec3], n: usize, d: Vec3) -> Vec3 {
    sample(px, n, d)
}

fn hammersley(i: u32, n: u32) -> Vec2 {
    vec2(i as f32 / n as f32, i.reverse_bits() as f32 * 2.328_306_4e-10)
}

fn texels(n: usize, f: impl Fn(Vec3) -> Vec3 + Sync) -> Vec<Vec3> {
    (0..6 * n * n)
        .into_par_iter()
        .map(|i| {
            let t = |k: usize| (k as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            f(dir(i / (n * n), t(i % n), t(i / n % n)))
        })
        .collect()
}

fn image(levels: Vec<Vec<Vec3>>, n: usize) -> Image {
    // Mips are stored per face: all levels of face 0, then face 1, and so on.
    let mut data = Vec::new();
    for face in 0..6 {
        for (l, px) in levels.iter().enumerate() {
            let m = (n >> l).max(1);
            for c in &px[face * m * m..(face + 1) * m * m] {
                for v in [c.x, c.y, c.z, 1.0] {
                    data.extend(half(v).to_le_bytes());
                }
            }
        }
    }
    let mut im = Image::new_uninit(Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: 6 }, TextureDimension::D2, TextureFormat::Rgba16Float, RenderAssetUsages::RENDER_WORLD);
    im.texture_descriptor.mip_level_count = levels.len() as u32;
    im.data = Some(data);
    im.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..Default::default() });
    im
}

pub fn half(v: f32) -> u16 {
    let b = v.clamp(0.0, 65000.0).to_bits();
    let e = (b >> 23) as i32 - 112;
    if e <= 0 { return if e < -10 { 0 } else { (((b & 0x7F_FFFF) | 0x80_0000) >> (14 - e)) as u16 }; }
    ((e as u32) << 10 | (b >> 13 & 0x3FF)) as u16
}

pub fn unhalf(h: u16) -> f32 {
    let (e, m) = ((h >> 10 & 31) as i32, (h & 1023) as f32);
    if e == 0 { m * 2f32.powi(-24) } else { (1.0 + m / 1024.0) * 2f32.powi(e - 15) }
}

/// Returns `(diffuse, specular)` maps for a cubemap of `n`² half-float RGBA faces.
pub fn filter(raw: &[u8], n: usize) -> (Image, Image) {
    let px: Vec<Vec3> = raw.par_chunks_exact(8).map(|c| { let f = |i: usize| unhalf(u16::from_le_bytes([c[i], c[i + 1]])); vec3(f(0), f(2), f(4)) }).collect();
    let mut base = Cube { n, px };
    while base.n > 128 {
        base = base.half();
    }
    let mut chain = vec![base];
    while chain.last().unwrap().n > 4 {
        let next = chain.last().unwrap().half();
        chain.push(next);
    }
    // Diffuse: second-order spherical harmonics capture cosine-convolved light almost exactly.
    let small = chain.iter().find(|c| c.n <= 32).unwrap_or(&chain[0]);
    let basis = |d: Vec3| [0.282095, 0.488603 * d.y, 0.488603 * d.z, 0.488603 * d.x, 1.092548 * d.x * d.y, 1.092548 * d.y * d.z, 0.315392 * (3.0 * d.z * d.z - 1.0), 1.092548 * d.x * d.z, 0.546274 * (d.x * d.x - d.y * d.y)];
    let mut sh = [Vec3::ZERO; 9];
    let mut total = 0.0;
    for (i, c) in small.px.iter().enumerate() {
        let t = |k: usize| (k as f32 + 0.5) / small.n as f32 * 2.0 - 1.0;
        let (u, v) = (t(i % small.n), t(i / small.n % small.n));
        let w = (1.0 + u * u + v * v).powf(-1.5);
        total += w;
        for (s, b) in sh.iter_mut().zip(basis(dir(i / (small.n * small.n), u, v))) {
            *s += *c * b * w;
        }
    }
    let k = 4.0 * std::f32::consts::PI / total;
    const A: [f32; 9] = [1.0, 0.666_667, 0.666_667, 0.666_667, 0.25, 0.25, 0.25, 0.25, 0.25];
    let diffuse = image(vec![texels(16, |d| basis(d).iter().zip(&sh).zip(A).map(|((b, s), a)| *s * *b * a * k).sum::<Vec3>().max(Vec3::ZERO))], 16);

    // Specular: GGX importance sampling, reading wider mips for wider lobes to keep it noise-free.
    let levels = chain.len();
    let n0 = chain[0].n;
    let spec = (0..levels)
        .map(|l| {
            if l == 0 {
                return chain[0].px.clone();
            }
            let rough = l as f32 / (levels - 1) as f32;
            let a = rough * rough;
            let count = 96u32;
            texels(n0 >> l, |n| {
                let (t, b) = n.any_orthonormal_pair();
                let (mut sum, mut w) = (Vec3::ZERO, 0.0);
                for i in 0..count {
                    let x = hammersley(i, count);
                    let cos = ((1.0 - x.y) / (1.0 + (a * a - 1.0) * x.y)).sqrt();
                    let sin = (1.0 - cos * cos).max(0.0).sqrt();
                    let (s, c) = (x.x * std::f32::consts::TAU).sin_cos();
                    let h = t * (sin * c) + b * (sin * s) + n * cos;
                    let r = h * (2.0 * n.dot(h)) - n;
                    let nl = n.dot(r);
                    if nl <= 0.0 { continue; }
                    let d = a * a / (std::f32::consts::PI * (cos * cos * (a * a - 1.0) + 1.0).powi(2));
                    let solid = 4.0 / (count as f32 * d).max(1e-6);
                    let texel = 4.0 * std::f32::consts::PI / (6 * n0 * n0) as f32;
                    let mip = (0.5 * (solid / texel).log2() + 0.5).clamp(0.0, (levels - 1) as f32);
                    sum += chain[mip as usize].sample(r).lerp(chain[(mip as usize + 1).min(levels - 1)].sample(r), mip.fract()) * nl;
                    w += nl;
                }
                sum / f32::max(w, 1e-4)
            })
        })
        .collect();
    (diffuse, image(spec, n0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_sky_stays_uniform() {
        let one: Vec<u8> = (0..32 * 32 * 6).flat_map(|_| [half(0.5), half(0.25), half(2.0), half(1.0)].map(|h| h.to_le_bytes()).concat()).collect();
        let (d, s) = filter(&one, 32);
        for im in [d, s] {
            for c in im.data.unwrap().chunks_exact(8) {
                let f = |i: usize| unhalf(u16::from_le_bytes([c[i], c[i + 1]]));
                assert!((f(0) - 0.5).abs() < 0.02 && (f(2) - 0.25).abs() < 0.02 && (f(4) - 2.0).abs() < 0.06, "{} {} {}", f(0), f(2), f(4));
            }
        }
    }

    #[test]
    fn directions_round_trip() {
        // A sky that stores its own direction must return it when sampled.
        let c = Cube { n: 32, px: texels(32, |d| d * 0.5 + 0.5) };
        for d in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z, vec3(0.3, -0.5, 0.8), vec3(-0.7, 0.2, -0.4)] {
            let d = d.normalize();
            assert!((c.sample(d) * 2.0 - 1.0).distance(d) < 0.05, "{d}");
        }
    }
}
