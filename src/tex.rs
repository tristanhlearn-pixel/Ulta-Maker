//! Procedural texture sets, evaluated on the GPU from WGSL and turned into mipmapped PBR maps.
use crate::gpu::{self, Bind};
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use rayon::prelude::*;

pub const NOISE: &str = include_str!("shaders/noise.wgsl");

#[derive(Clone, Debug)]
pub struct TexSpec {
    pub size: UVec2,
    pub code: String,
    pub functions: String,
    /// `(name, value, components)`.
    pub uniforms: Vec<(String, Vec4, u8)>,
    /// Relief depth divided by the texture's real-world width; sets how strong the normals are.
    pub relief: f32,
    pub clamp: bool,
    /// Images readable in the code as `name(uv)`.
    pub inputs: Vec<(String, RawImage)>,
}

/// CPU pixels, linear RGBA.
#[derive(Clone, Debug)]
pub struct RawImage {
    pub size: UVec2,
    pub data: std::sync::Arc<Vec<[f32; 4]>>,
}

#[derive(Clone, Debug)]
pub struct TexSet {
    pub albedo: Option<Handle<Image>>,
    pub normal: Option<Handle<Image>>,
    pub orm: Option<Handle<Image>>,
    pub emissive: Option<Handle<Image>>,
    pub size: UVec2,
    pub has_alpha: bool,
    /// Stops at its edges instead of repeating.
    pub clamp: bool,
    /// Mean linear albedo, for light baking.
    pub average: Vec3,
    /// Stands for the definition, whatever size it was drawn at and by which graphics card.
    pub id: u64,
}

impl Default for TexSet {
    fn default() -> Self {
        TexSet { albedo: None, normal: None, orm: None, emissive: None, size: UVec2::ZERO, has_alpha: false, clamp: false, average: Vec3::ONE, id: 0 }
    }
}

fn uniform_lines(u: &[(String, Vec4, u8)]) -> String {
    u.iter().enumerate().map(|(i, (n, _, c))| format!("    let {n} = G.user[{i}]{};\n", swizzle(*c))).collect()
}

pub fn swizzle(c: u8) -> &'static str {
    match c {
        1 => ".x",
        2 => ".xy",
        3 => ".xyz",
        _ => "",
    }
}

pub fn source(spec: &TexSpec) -> String {
    let mut inputs = String::new();
    for (i, (n, _)) in spec.inputs.iter().enumerate() {
        let b = i + 2;
        inputs += &format!(
            "@group(0) @binding({b}) var<storage, read> in_{i}: array<vec4<f32>>;\nfn {n}_px(p: vec2<i32>) -> vec4<f32> {{ let s = vec2<i32>(G.inputs[{i}].xy); let q = p - s * vec2<i32>(floor(vec2<f32>(p) / vec2<f32>(s))); return in_{i}[q.x + q.y * s.x]; }}\nfn {n}(uv: vec2<f32>) -> vec4<f32> {{ let p = uv * vec2<f32>(G.inputs[{i}].xy) - 0.5; let i = vec2<i32>(floor(p)); let f = fract(p); return mix(mix({n}_px(i), {n}_px(i + vec2<i32>(1, 0)), f.x), mix({n}_px(i + vec2<i32>(0, 1)), {n}_px(i + vec2<i32>(1, 1)), f.x), f.y); }}\n"
        );
    }
    format!(
        "struct Globals {{ size: vec4<u32>, inputs: array<vec4<u32>, 4>, user: array<vec4<f32>, 16> }};
@group(0) @binding(0) var<uniform> G: Globals;
@group(0) @binding(1) var<storage, read_write> out: array<vec4<u32>>;
{NOISE}
{inputs}
struct Tex {{ albedo: vec3<f32>, alpha: f32, emissive: vec3<f32>, height: f32, rough: f32, metal: f32, ao: f32 }};
{}
fn texture(uv: vec2<f32>, px: vec2<f32>) -> Tex {{
    var s: Tex;
    s.albedo = vec3<f32>(0.5); s.alpha = 1.0; s.height = 0.5; s.rough = 0.8; s.metal = 0.0; s.ao = 1.0;
{}    {{
{}
    }}
    return s;
}}
fn to_srgb(c: vec3<f32>) -> vec3<f32> {{ let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)); return select(1.055 * pow(x, vec3<f32>(1.0 / 2.4)) - 0.055, x * 12.92, x <= vec3<f32>(0.0031308)); }}
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {{
    let p = vec2<u32>(id.x, id.y + G.size.z);
    if p.x >= G.size.x || id.y >= G.size.w {{ return; }}
    let px = vec2<f32>(p) + 0.5;
    let s = texture(px / vec2<f32>(G.size.xy), px);
    out[id.x + id.y * G.size.x] = vec4<u32>(pack4x8unorm(vec4<f32>(to_srgb(s.albedo), s.alpha)), pack4x8unorm(vec4<f32>(s.ao, s.rough, s.metal, 1.0)), pack4x8unorm(vec4<f32>(to_srgb(s.emissive), 1.0)), bitcast<u32>(s.height));
}}
",
        crate::gpu::own("functions", &spec.functions),
        uniform_lines(&spec.uniforms),
        crate::gpu::own("code", &spec.code)
    )
}

pub fn bake(world: &mut World, spec: &TexSpec) -> Result<TexSet, String> {
    let (w, h) = (spec.size.x.clamp(1, 8192), spec.size.y.clamp(1, 8192));
    let src = source(spec);
    let mut px: Vec<[u32; 4]> = Vec::with_capacity((w * h) as usize);
    // Strips keep large bakes within binding limits and avoid long GPU stalls.
    let rows = (4_194_304 / w).clamp(8, h.max(8));
    let mut y = 0;
    while y < h {
        let n = rows.min(h - y);
        let mut g = vec![0u32; 4 + 16 + 64];
        g[..4].copy_from_slice(&[w, h, y, n]);
        for (i, (_, im)) in spec.inputs.iter().enumerate() {
            g[4 + i * 4..6 + i * 4].copy_from_slice(&[im.size.x, im.size.y]);
        }
        for (i, (_, v, _)) in spec.uniforms.iter().enumerate() {
            g[20 + i * 4..24 + i * 4].copy_from_slice(&v.to_array().map(f32::to_bits));
        }
        let mut binds = vec![Bind::Uniform(bytemuck::cast_slice(&g)), Bind::Out((w * n * 16) as u64)];
        for (_, im) in &spec.inputs {
            binds.push(Bind::Storage(bytemuck::cast_slice(&im.data)));
        }
        let r = gpu::run(world, &src, &binds, [w.div_ceil(8), n.div_ceil(8), 1])?;
        px.extend_from_slice(bytemuck::cast_slice(&r[0]));
        y += n;
    }
    let height: Vec<f32> = px.par_iter().map(|p| f32::from_bits(p[3])).collect();
    if let Some(i) = height.iter().position(|h| !h.is_finite()) {
        return Err(format!("the texture code produced a non-finite height at uv ({:.3}, {:.3})", (i as u32 % w) as f32 / w as f32, (i as u32 / w) as f32 / h as f32));
    }
    let flat = height.par_iter().all(|x| (*x - height[0]).abs() < 1e-5);
    let col = |i: usize| -> Vec<[u8; 4]> { px.par_iter().map(|p| p[i].to_le_bytes()).collect() };
    let albedo = col(0);
    let has_alpha = albedo.par_iter().any(|p| p[3] < 250);
    let average = mean(&albedo);
    let id = gpu::hash((&src, spec.uniforms.iter().flat_map(|u| u.1.to_array().map(f32::to_bits)).collect::<Vec<_>>(), spec.inputs.iter().map(|(_, i)| (i.size, i.data.iter().step_by(97).map(|p| p.map(f32::to_bits)).collect::<Vec<_>>())).collect::<Vec<_>>()));
    let emissive = col(2);
    let glows = emissive.par_iter().any(|p| p[0] > 0 || p[1] > 0 || p[2] > 0);
    let normal = (!flat).then(|| normals(&height, w, h, spec.relief, spec.clamp));
    let mut images = world.resource_mut::<Assets<Image>>();
    let mut add = |d: Vec<[u8; 4]>, srgb: bool| Some(images.add(image(d, w, h, srgb, spec.clamp)));
    Ok(TexSet { albedo: add(albedo, true), normal: normal.and_then(|n| add(n, false)), orm: add(col(1), false), emissive: if glows { add(emissive, true) } else { None }, clamp: spec.clamp, size: uvec2(w, h), has_alpha, average, id })
}

/// Average colour in linear light.
pub fn mean(p: &[[u8; 4]]) -> Vec3 {
    let n = (p.len() / 4096).max(1);
    let (s, k) = p.iter().step_by(n).fold((Vec3::ZERO, 0.0), |(s, k), c| { let l = Color::srgb_u8(c[0], c[1], c[2]).to_linear(); (s + vec3(l.red, l.green, l.blue), k + 1.0) });
    s / k
}

/// Tangent-space normals from height, with the height kept in alpha.
pub fn normals(height: &[f32], w: u32, h: u32, relief: f32, clamp: bool) -> Vec<[u8; 4]> {
    let at = |x: i32, y: i32| {
        let (x, y) = if clamp { (x.clamp(0, w as i32 - 1), y.clamp(0, h as i32 - 1)) } else { (x.rem_euclid(w as i32), y.rem_euclid(h as i32)) };
        height[x as usize + y as usize * w as usize]
    };
    (0..height.len())
        .into_par_iter()
        .map(|i| {
            let (x, y) = ((i as u32 % w) as i32, (i as u32 / w) as i32);
            // Scharr weights: less directional bias than central differences.
            let dx = (at(x + 1, y - 1) - at(x - 1, y - 1)) * 3.0 + (at(x + 1, y) - at(x - 1, y)) * 10.0 + (at(x + 1, y + 1) - at(x - 1, y + 1)) * 3.0;
            let dy = (at(x - 1, y + 1) - at(x - 1, y - 1)) * 3.0 + (at(x, y + 1) - at(x, y - 1)) * 10.0 + (at(x + 1, y + 1) - at(x + 1, y - 1)) * 3.0;
            let k = relief * w as f32 / 32.0;
            let n = vec3(-dx * k, -dy * k, 1.0).normalize() * 0.5 + 0.5;
            [n.x, n.y, n.z, at(x, y).clamp(0.0, 1.0)].map(|v| (v * 255.0 + 0.5) as u8)
        })
        .collect()
}

/// Builds a GPU image with a full mip chain, filtered in linear light.
pub fn image(data: Vec<[u8; 4]>, w: u32, h: u32, srgb: bool, clamp: bool) -> Image {
    let lut: Vec<f32> = (0..256).map(|i| { let x = i as f32 / 255.0; if !srgb { x } else if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } }).collect();
    let enc = |x: f32| ((if !srgb { x } else if x <= 0.003_130_8 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }) * 255.0 + 0.5) as u8;
    let mut all = Vec::with_capacity(data.len() * 6);
    let (mut lvl, mut lw, mut lh, mut mips) = (data, w, h, 1);
    // Cut-out textures (leaves, grates) would fade away with distance, because averaging pushes
    // alpha below the cut. Each smaller level is adjusted to keep the same share of visible pixels.
    let cut = srgb && lvl.iter().any(|p| p[3] < 250);
    let share = |l: &[[u8; 4]], k: f32| l.iter().filter(|p| p[3] as f32 * k >= 127.5).count() as f32 / l.len() as f32;
    let want = if cut { share(&lvl, 1.0) } else { 1.0 };
    loop {
        if cut && mips > 1 && want > 0.0 {
            let (mut a, mut b) = (0.25, 8.0);
            for _ in 0..12 {
                let m = (a + b) * 0.5;
                if share(&lvl, m) < want { a = m } else { b = m }
            }
            let out: Vec<[u8; 4]> = lvl.iter().map(|p| [p[0], p[1], p[2], (p[3] as f32 * b).round().min(255.0) as u8]).collect();
            all.extend_from_slice(bytemuck::cast_slice(&out));
        } else {
            all.extend_from_slice(bytemuck::cast_slice(&lvl));
        }
        if lw == 1 && lh == 1 {
            break;
        }
        let (nw, nh) = ((lw / 2).max(1), (lh / 2).max(1));
        lvl = (0..nw * nh)
            .into_par_iter()
            .map(|i| {
                let (x, y) = (i % nw * 2, i / nw * 2);
                let p = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| lvl[((x + a).min(lw - 1) + (y + b).min(lh - 1) * lw) as usize]);
                // Hidden pixels must not tint the visible ones.
                let w = p.map(|q| if cut { q[3] as f32 + 0.5 } else { 1.0 });
                let sum: f32 = w.iter().sum();
                let c = |k: usize| enc(p.iter().zip(w).map(|(q, w)| lut[q[k] as usize] * w).sum::<f32>() / sum);
                [c(0), c(1), c(2), (p.iter().map(|q| q[3] as u32).sum::<u32>() / 4) as u8]
            })
            .collect();
        (lw, lh) = (nw, nh);
        mips += 1;
    }
    let mut im = Image::new_uninit(Extent3d { width: w, height: h, depth_or_array_layers: 1 }, TextureDimension::D2, if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm }, RenderAssetUsages::RENDER_WORLD);
    im.texture_descriptor.mip_level_count = mips;
    im.data = Some(all);
    im.sampler = ImageSampler::Descriptor(crate::mat::sampler(if clamp { ImageAddressMode::ClampToEdge } else { ImageAddressMode::Repeat }));
    im
}

/// Reads a PNG or JPEG into linear floats.
pub fn load_raw(path: &std::path::Path) -> Result<RawImage, String> {
    let im = image::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // Photographed skies are far brighter than white in places.
    if matches!(im, image::DynamicImage::ImageRgb32F(_) | image::DynamicImage::ImageRgba32F(_)) {
        let im = im.to_rgba32f();
        return Ok(RawImage { size: uvec2(im.width(), im.height()), data: std::sync::Arc::new(im.pixels().map(|p| p.0).collect()) });
    }
    let im = im.to_rgba8();
    let size = uvec2(im.width(), im.height());
    let d = im.pixels().map(|p| { let c = Color::srgba_u8(p[0], p[1], p[2], p[3]).to_linear(); [c.red, c.green, c.blue, c.alpha] }).collect();
    Ok(RawImage { size, data: std::sync::Arc::new(d) })
}

/// Where the sun stands in a picture of the whole sky: azimuth (0 is -Z, 90 is +X) and elevation in degrees.
/// None if nothing in it is much brighter than the rest, as under clouds.
pub fn brightest(im: &RawImage) -> Option<(f32, f32)> {
    let (w, h) = (im.size.x as usize, im.size.y as usize);
    let l = |i: usize| { let c = im.data[i]; c[0] * 0.21 + c[1] * 0.72 + c[2] * 0.07 };
    // Only the upper half can hold the sun.
    let n = w * (h / 2);
    if n == 0 { return None; }
    let (top, sum) = (0..n).fold((0.0f32, 0.0f64), |(m, s), i| (m.max(l(i)), s + l(i).min(10.0) as f64));
    if top < (sum / n as f64) as f32 * 12.0 { return None; }
    // The middle of everything nearly as bright, as directions, so that the seam does not matter.
    let mut d = Vec3::ZERO;
    for i in (0..n).filter(|i| l(*i) > top * 0.5) {
        let (a, v) = (((i % w) as f32 + 0.5) / w as f32 * std::f32::consts::TAU - std::f32::consts::PI, ((i / w) as f32 + 0.5) / h as f32 * std::f32::consts::PI);
        d += vec3(a.sin() * v.sin(), v.cos(), -a.cos() * v.sin());
    }
    let d = d.normalize_or(Vec3::Y);
    Some((d.x.atan2(-d.z).to_degrees().rem_euclid(360.0), d.y.asin().to_degrees()))
}

/// Draws text into a mask readable by texture code, for signs, stencils and labels.
/// Lines are centred; `size` is the letter height as a fraction of the image height.
pub fn text(s: &str, w: u32, h: u32, size: f32, align: f32, font: &[u8]) -> RawImage {
    use ab_glyph::{Font, FontRef, ScaleFont, point};
    let font = FontRef::try_from_slice(font).expect("checked when loaded");
    let sf = font.as_scaled(size * h as f32);
    let lines: Vec<&str> = s.split('\n').collect();
    let mut px = vec![[0f32, 0.0, 0.0, 1.0]; (w * h) as usize];
    let lh = sf.height();
    let mut y = (h as f32 - lh * lines.len() as f32) * 0.5 + sf.ascent();
    for l in lines {
        let width: f32 = l.chars().map(|c| sf.h_advance(font.glyph_id(c))).sum();
        let mut x = (w as f32 - width) * align;
        for c in l.chars() {
            let id = font.glyph_id(c);
            let g = id.with_scale_and_position(size * h as f32, point(x, y));
            x += sf.h_advance(id);
            if let Some(o) = font.outline_glyph(g) {
                let b = o.px_bounds();
                o.draw(|dx, dy, v| {
                    let (i, j) = (b.min.x as i32 + dx as i32, b.min.y as i32 + dy as i32);
                    if i >= 0 && j >= 0 && (i as u32) < w && (j as u32) < h { let p = &mut px[(i as u32 + j as u32 * w) as usize]; let m = p[0].max(v); *p = [m, m, m, 1.0]; }
                });
            }
        }
        y += lh;
    }
    RawImage { size: uvec2(w, h), data: std::sync::Arc::new(px) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn leaves_stay_visible_in_small_mips() {
        let n = 256u32;
        // Thin green needles on transparent black: 3 of every 8 columns.
        let px: Vec<[u8; 4]> = (0..n * n).map(|i| if i % n % 8 < 3 { [40, 90, 30, 255] } else { [0, 0, 0, 0] }).collect();
        let im = super::image(px, n, n, true, false);
        let d = im.data.unwrap();
        let (mut o, mut w) = (0usize, n as usize);
        for level in 0..6 {
            let l: Vec<[u8; 4]> = d[o..o + w * w * 4].chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
            let seen: Vec<_> = l.iter().filter(|p| p[3] >= 128).collect();
            let share = seen.len() as f32 / l.len() as f32;
            assert!(share > 0.3, "level {level} shows {share}");
            assert!(seen.iter().all(|p| p[1] > 75), "level {level} was darkened by hidden pixels");
            o += w * w * 4;
            w /= 2;
        }
    }
}
