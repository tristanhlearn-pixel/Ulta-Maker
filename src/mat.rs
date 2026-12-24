//! Materials: physically based shading plus arbitrary WGSL in the vertex, surface and light stages.
use crate::tex::{NOISE, TexSet, swizzle};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey, MeshPipelineKey, StandardMaterialFlags};
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::render::render_resource::{AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use std::collections::HashMap;
use std::sync::{LazyLock, RwLock};

const TEMPLATE: &str = include_str!("shaders/material.wesl");
pub const MAX_USER_TEXTURES: usize = 8;
pub const MAX_UNIFORMS: usize = 16;

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct UltraParams {
    pub base: Vec4,
    pub surf: Vec4,
    pub map: Vec4,
    pub emissive: Vec4,
    pub flags: UVec4,
    /// Colour light turns inside the material, and the distance that takes.
    pub absorb: Vec4,
    /// Refraction index, stretch of highlights and its direction.
    pub more: Vec4,
    pub user: [Vec4; MAX_UNIFORMS],
}

/// Everything about a material that needs a pipeline of its own. The shader is named by the hash of
/// its source: keys must be plain data, so the handle itself lives in [`POOL`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UltraKey {
    shader: u64,
    clearcoat: bool,
    anisotropy: bool,
    subsurface: bool,
    transmission: bool,
    weather: bool,
    cull: Option<Face>,
    depth_bias: i32,
}

/// Whether the scene has had any weather. Code for wet and snowy surfaces is only compiled in once it has.
static WEATHER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_weather(w: &mut World, on: bool) {
    if WEATHER.swap(on, std::sync::atomic::Ordering::Relaxed) == on { return; }
    // Every material looks for its pipelines again.
    if let Some(mut a) = w.get_resource_mut::<Assets<SolidMat>>() { a.iter_mut().for_each(|(_, mut m)| { let _ = &mut *m; }); }
    if let Some(mut a) = w.get_resource_mut::<Assets<WarpMat>>() { a.iter_mut().for_each(|(_, mut m)| { let _ = &mut *m; }); }
}

/// Materials with identical code share one shader, and therefore pipelines and batches.
static POOL: LazyLock<RwLock<HashMap<u64, Handle<Shader>>>> = LazyLock::new(Default::default);

fn pooled(key: u64) -> Option<Handle<Shader>> {
    POOL.read().unwrap_or_else(|e| e.into_inner()).get(&key).cloned()
}

/// `Solid` never moves vertices, which lets the renderer merge its depth and shadow draws across
/// materials. `Warp` runs the material's vertex code in every pass.
///
/// These are whole materials rather than extensions of Bevy's standard one: that one brings a dozen
/// texture slots nobody would use, and Apple's graphics allow only 16 samplers in one shader. For the
/// same reason all textures share two samplers, one that repeats and one that stops at the edge.
macro_rules! material {
    ($name:ident, $warp:expr, $vertex:expr) => {
        #[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
        #[data(50, UltraParams, binding_array(101))]
        #[bindless(index_table(range(50..67), binding(100)))]
        #[bind_group_data(UltraKey)]
        pub struct $name {
            pub params: UltraParams,
            #[texture(51)]
            #[sampler(52)]
            pub wrap: Option<Handle<Image>>,
            #[texture(53)]
            #[sampler(54)]
            pub edge: Option<Handle<Image>>,
            #[texture(55)]
            pub t0: Option<Handle<Image>>,
            #[texture(56)]
            pub t1: Option<Handle<Image>>,
            #[texture(57)]
            pub t2: Option<Handle<Image>>,
            #[texture(58)]
            pub t3: Option<Handle<Image>>,
            #[texture(59)]
            pub t4: Option<Handle<Image>>,
            #[texture(60)]
            pub t5: Option<Handle<Image>>,
            #[texture(61)]
            pub t6: Option<Handle<Image>>,
            #[texture(62)]
            pub t7: Option<Handle<Image>>,
            #[texture(63)]
            pub t8: Option<Handle<Image>>,
            #[texture(64)]
            pub t9: Option<Handle<Image>>,
            #[texture(65)]
            pub t10: Option<Handle<Image>>,
            #[texture(66)]
            pub t11: Option<Handle<Image>>,
            pub alpha: AlphaMode,
            pub key: UltraKey,
        }
        impl From<&$name> for UltraParams {
            fn from(e: &$name) -> Self {
                e.params
            }
        }
        impl From<&$name> for UltraKey {
            fn from(e: &$name) -> Self {
                UltraKey { weather: WEATHER.load(std::sync::atomic::Ordering::Relaxed) && e.params.flags.y & 2 == 0, ..e.key }
            }
        }
        impl Material for $name {
            fn vertex_shader() -> ShaderRef {
                $vertex
            }
            fn fragment_shader() -> ShaderRef {
                PLACEHOLDER.into()
            }
            fn prepass_vertex_shader() -> ShaderRef {
                $vertex
            }
            fn prepass_fragment_shader() -> ShaderRef {
                PLACEHOLDER.into()
            }
            fn alpha_mode(&self) -> AlphaMode {
                self.alpha
            }
            fn depth_bias(&self) -> f32 {
                self.key.depth_bias as f32
            }
            fn reads_view_transmission_texture(&self) -> bool {
                self.key.transmission
            }
            fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, key: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
                specialize(d, key.bind_group_data, key.mesh_key, $warp);
                Ok(())
            }
        }
    };
}

/// Points a pipeline at the material's own shader and tells Bevy's lighting code which parts it needs.
fn specialize(d: &mut RenderPipelineDescriptor, k: UltraKey, mesh: MeshPipelineKey, warp: bool) {
    if let Some(s) = pooled(k.shader) {
        // Materials that stay put use the engine's own vertex stage, so their depth matches the
        // depth pass to the last bit.
        if warp { d.vertex.shader = s.clone(); }
        if let Some(f) = &mut d.fragment { f.shader = s; }
    }
    if let Some(f) = &mut d.fragment {
        if k.weather { f.shader_defs.push("ULTRA_WEATHER".into()); }
        let behind = k.transmission && mesh.contains(MeshPipelineKey::VIEW_TRANSMISSION_TEXTURE);
        for (on, name) in [(k.clearcoat, "CLEARCOAT"), (k.anisotropy, "ANISOTROPY"), (k.subsurface, "DIFFUSE_TRANSMISSION"), (behind, "SPECULAR_TRANSMISSION"), (k.subsurface || behind, "DIFFUSE_OR_SPECULAR_TRANSMISSION")] {
            if on { f.shader_defs.push(format!("STANDARD_MATERIAL_{name}").into()); }
        }
        // Depth of see-through things is not in the depth pass, so neither are their normals.
        if behind { f.shader_defs.retain(|x| x != &"LOAD_PREPASS_NORMALS".into()); }
    }
    // Views that mirror the world, such as reflections, show the other side of every triangle.
    let flip = mesh.contains(MeshPipelineKey::INVERT_CULLING);
    d.primitive.cull_mode = k.cull.map(|c| if flip { if c == Face::Back { Face::Front } else { Face::Back } } else { c });
    if let Some(z) = &mut d.depth_stencil { z.bias.constant = k.depth_bias; }
}

/// Swapped for the material's own shader in `specialize`; only its presence matters.
pub const PLACEHOLDER: Handle<Shader> = bevy::asset::uuid_handle!("5b0c0f0e-6d2a-4a52-9f0b-3b2f0a5f7c11");
/// One-pixel images that exist for their samplers, which Bevy only binds along with a picture.
const WRAP: Handle<Image> = bevy::asset::uuid_handle!("0f3f2f0e-0c39-4f0c-8f39-5d1f6f0b7a01");
const EDGE: Handle<Image> = bevy::asset::uuid_handle!("0f3f2f0e-0c39-4f0c-8f39-5d1f6f0b7a02");

material!(SolidMat, false, ShaderRef::Default);
material!(WarpMat, true, PLACEHOLDER.into());

/// Handle to either kind.
#[derive(Clone, Debug, PartialEq)]
pub enum Mat {
    Solid(Handle<SolidMat>),
    Warp(Handle<WarpMat>),
}

impl Mat {
    pub fn insert(&self, e: &mut EntityWorldMut) {
        match self {
            Mat::Solid(h) => e.insert(MeshMaterial3d(h.clone())),
            Mat::Warp(h) => e.insert(MeshMaterial3d(h.clone())),
        };
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Blend {
    #[default]
    Opaque,
    Clip,
    Alpha,
    Add,
    Multiply,
    Premultiplied,
}

#[derive(Clone, Debug)]
pub struct MatSpec {
    pub color: Vec4,
    pub rough: f32,
    pub metal: f32,
    pub normal: f32,
    pub ao: f32,
    /// Real-world width of one texture repeat.
    pub size: f32,
    pub triplanar: bool,
    /// Patterns belong to the object and move with it, instead of lying in the world.
    pub own_space: bool,
    /// Gets wet and snowed on.
    pub weather: bool,
    pub parallax: f32,
    pub untile: f32,
    pub emissive: Vec3,
    pub wind: f32,
    pub unlit: bool,
    pub blend: Blend,
    pub double_sided: bool,
    pub cull: Option<Face>,
    pub reflectance: f32,
    pub clearcoat: f32,
    pub clearcoat_rough: f32,
    pub transmission: f32,
    pub thickness: f32,
    pub ior: f32,
    pub absorb: Option<(Vec3, f32)>,
    pub subsurface: f32,
    pub anisotropy: f32,
    pub anisotropy_angle: f32,
    pub depth_bias: f32,
    pub fog: bool,
    pub maps: TexSet,
    /// Correction for light baking when shader code changes the overall colour.
    pub average: Vec3,
    /// Name in the shader, picture, and whether it stops at its edges.
    pub textures: Vec<(String, Handle<Image>, bool)>,
    pub uniforms: Vec<(String, Vec4, u8)>,
    pub vertex: String,
    pub surface: String,
    pub light: String,
    pub functions: String,
}

impl Default for MatSpec {
    fn default() -> Self {
        MatSpec {
            color: Vec4::ONE, rough: 0.7, metal: 0.0, normal: 1.0, ao: 1.0, size: 1.0, triplanar: false, own_space: false, weather: true, parallax: 0.0, untile: 0.0, emissive: Vec3::ZERO, wind: 0.0,
            unlit: false, blend: Blend::Opaque, double_sided: false, cull: Some(Face::Back), reflectance: 0.5, clearcoat: 0.0, clearcoat_rough: 0.1, transmission: 0.0,
            thickness: 0.0, ior: 1.5, absorb: None, subsurface: 0.0, anisotropy: 0.0, anisotropy_angle: 0.0, depth_bias: 0.0, fog: true, maps: TexSet::default(), average: Vec3::ONE, textures: vec![], uniforms: vec![],
            vertex: String::new(), surface: String::new(), light: String::new(), functions: String::new(),
        }
    }
}

impl MatSpec {
    pub fn moves_vertices(&self) -> bool {
        self.wind != 0.0 || !self.vertex.trim().is_empty()
    }

    pub fn params(&self) -> UltraParams {
        let mut user = [Vec4::ZERO; MAX_UNIFORMS];
        for (i, u) in self.uniforms.iter().enumerate() {
            user[i] = u.1;
        }
        let m = &self.maps;
        let flags = m.albedo.is_some() as u32 | (m.normal.is_some() as u32) << 1 | (m.orm.is_some() as u32) << 2 | (m.emissive.is_some() as u32) << 3;
        let mut std = StandardMaterialFlags::empty();
        std.set(StandardMaterialFlags::DOUBLE_SIDED, self.double_sided);
        std.set(StandardMaterialFlags::UNLIT, self.unlit);
        std.set(StandardMaterialFlags::FOG_ENABLED, self.fog);
        std.set(StandardMaterialFlags::ATTENUATION_ENABLED, self.absorb.is_some());
        let std = std.bits() | match self.blend { Blend::Opaque => 0, Blend::Clip => 1, Blend::Alpha => 2, Blend::Premultiplied => 3, Blend::Add => 4, Blend::Multiply => 5 } << 29;
        let turn = Vec2::from_angle(self.anisotropy_angle.to_radians());
        UltraParams {
            base: self.color,
            // With texture maps the material's own roughness and metalness act as multipliers.
            surf: vec4(self.rough, self.metal, self.normal, self.ao),
            map: vec4(self.size, self.triplanar as u32 as f32, self.parallax, self.untile),
            emissive: self.emissive.extend(self.wind),
            flags: uvec4(flags, self.unlit as u32 | !self.weathers() as u32 * 2, self.own_space as u32, std),
            absorb: self.absorb.map_or(Vec4::ONE, |a| a.0.extend(a.1)),
            more: vec4(self.ior, self.anisotropy, turn.x, turn.y),
            user,
        }
    }

    /// Uses `scene(...)`. Such a surface paints over what is behind it, so it counts as solid.
    fn sees_behind(&self) -> bool {
        self.surface.contains("scene(") || self.functions.contains("scene(")
    }

    pub fn see_through(&self) -> bool {
        !matches!(self.blend, Blend::Opaque | Blend::Clip) || self.transmission > 0.0 || self.sees_behind() || self.surface.contains("s.transmission")
    }

    fn alpha(&self) -> AlphaMode {
        if self.sees_behind() { return if self.blend == Blend::Clip { AlphaMode::Mask(0.5) } else { AlphaMode::Opaque }; }
        match self.blend {
            Blend::Opaque => AlphaMode::Opaque,
            Blend::Clip => AlphaMode::Mask(0.5),
            Blend::Alpha => AlphaMode::Blend,
            Blend::Add => AlphaMode::Add,
            Blend::Multiply => AlphaMode::Multiply,
            Blend::Premultiplied => AlphaMode::Premultiplied,
        }
    }

    /// Whether it gets wet and snowed on.
    fn weathers(&self) -> bool {
        self.weather && !self.unlit && self.transmission <= 0.0 && matches!(self.blend, Blend::Opaque | Blend::Clip)
    }

    fn key(&self, shader: u64) -> UltraKey {
        // Shader code may switch these on by itself, so it counts as using them.
        let sets = |f: &str| self.surface.contains(f);
        UltraKey {
            shader,
            clearcoat: self.clearcoat > 0.0 || sets("s.clearcoat"),
            anisotropy: self.anisotropy != 0.0,
            subsurface: self.subsurface > 0.0 || sets("s.subsurface"),
            transmission: self.transmission > 0.0 || sets("s.transmission") || self.sees_behind(),
            weather: false,
            cull: if self.double_sided { None } else { self.cull },
            depth_bias: self.depth_bias as i32,
        }
    }

    pub fn shader_source(&self) -> String {
        let mut samplers = String::new();
        let own = self.maps.clamp;
        let names = ["tex0", "tex1", "tex2", "tex3"].into_iter().map(|n| (n.to_string(), own)).chain(self.textures.iter().map(|t| (t.0.clone(), t.2)));
        for (i, (n, clamp)) in names.enumerate() {
            let (s, b) = if clamp { ("us_edge", "edge") } else { ("us_wrap", "wrap") };
            for (suffix, args, call, rest) in [("", "", "textureSampleBias", "view.mip_bias"), ("_grad", ", dx: vec2<f32>, dy: vec2<f32>", "textureSampleGrad", "dx, dy"), ("_lod", ", lod: f32", "textureSampleLevel", "lod")] {
                samplers += &format!("fn {n}{suffix}(uv: vec2<f32>{args}) -> vec4<f32> {{\n@if(BINDLESS)\n    return {call}(bindless_textures_2d[ultra_indices[g_slot].T{i}], bindless_samplers_filtering[ultra_indices[g_slot].{b}], uv, {rest});\n@if(!BINDLESS)\n    return {call}(ut{i}, {s}, uv, {rest});\n}}\n");
            }
        }
        let user: String = self.uniforms.iter().enumerate().map(|(i, u)| format!("    let {} = U.user[{i}]{};\n", u.0, swizzle(u.2))).collect();
        let defaults = format!(
            "s.reflectance = {:?}; s.clearcoat = {:?}; s.clearcoatRough = {:?}; s.transmission = {:?}; s.subsurface = {:?}; s.thickness = {:?};",
            self.reflectance, self.clearcoat, self.clearcoat_rough, self.transmission, self.subsurface, self.thickness
        );
        TEMPLATE
            .replace("const WHITE_NITS: f32 = 0.0;//@WHITE", &format!("const WHITE_NITS: f32 = {:?};", crate::env::white()))
            .replace("//@SAMPLERS", &samplers)
            .replace("//@NOISE", NOISE)
            .replace("//@FUNCTIONS", &self.functions)
            .replace("//@SURF_DEFAULTS", &defaults)
            .replace("//@USER_VERTEX", &user)
            .replace("//@USER_SURFACE", &user)
            .replace("//@USER_LIGHT", &user)
            .replace("//@VERTEX", &self.vertex)
            .replace("//@SURFACE", &self.surface)
            .replace("//@LIGHT", &self.light)
    }
}

/// Checks a material's own code in a small stand-in for the full shader, which only the graphics card's
/// compiler gets to see whole. Takes a few milliseconds and names the line that is wrong.
pub fn check(m: &MatSpec) -> Result<(), String> {
    let parts = [&m.vertex, &m.surface, &m.light, &m.functions];
    // Code that reaches into Bevy's own shader modules is beyond the stand-in.
    if parts.iter().all(|p| p.trim().is_empty()) || parts.iter().any(|p| p.contains("::")) { return Ok(()); }
    let cut = |a: &str, b: &str| { let i = TEMPLATE.find(a).expect("template"); &TEMPLATE[i..i + TEMPLATE[i..].find(b).expect("template")] };
    let own = crate::gpu::own;
    let user: String = m.uniforms.iter().enumerate().map(|(i, u)| format!("let {} = U.user[{i}]{};\n", u.0, swizzle(u.2))).collect();
    let tex: String = ["tex0", "tex1", "tex2", "tex3"].into_iter().chain(m.textures.iter().map(|t| t.0.as_str())).map(|n| format!("fn {n}(uv: vec2<f32>) -> vec4<f32> {{ return vec4<f32>(uv, uv); }}\nfn {n}_grad(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {{ return vec4<f32>(uv, dx); }}\nfn {n}_lod(uv: vec2<f32>, lod: f32) -> vec4<f32> {{ return vec4<f32>(uv, lod, lod); }}\n")).collect();
    let src = format!(
        "{}{}{}
struct View {{ world_position: vec3<f32>, exposure: f32, viewport: vec4<f32>, mip_bias: f32, clip_from_world: mat4x4<f32>, world_from_clip: mat4x4<f32>, world_from_view: mat4x4<f32>, view_from_world: mat4x4<f32>, clip_from_view: mat4x4<f32>, view_from_clip: mat4x4<f32> }};
var<private> view: View;
var<private> ultra: UltraParams;
var<private> g_frame: mat3x3<f32>;
fn params() -> UltraParams {{ return ultra; }}
{tex}
fn wind_sway(p: vec3<f32>, origin: vec3<f32>, t: f32, amount: f32) -> vec3<f32> {{ return p; }}
fn behind(c: Ctx) -> f32 {{ return 1.0; }}
fn scene(c: Ctx, offset: vec2<f32>, blur: f32) -> vec3<f32> {{ return vec3<f32>(blur); }}
{}
fn check_vertex(lp: vec3<f32>, origin: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, time: f32, tag: u32) -> vec3<f32> {{
    var p = lp; var n = vec3<f32>(0.0, 1.0, 0.0); var mask = vec2<f32>(1.0); let U = params();
    {{ {user}{} }}
    return p + n + vec3<f32>(mask, 0.0);
}}
fn check_surface(c: Ctx) -> Surf {{
    var s: Surf; let U = params(); let flags = U.flags.x; let time = c.time; let uv = c.uv;
    {{ {user}{} }}
    return s;
}}
fn check_light(c: Ctx, s0: Surf) -> vec4<f32> {{
    var s = s0; var color = vec4<f32>(1.0); let U = params(); let time = c.time;
    {{ {user}{} }}
    return color;
}}
@fragment fn main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {{ var c: Ctx; c.wpos = at.xyz; c.pos = at.xyz; let s = check_surface(c); return check_light(c, s) + vec4<f32>(check_vertex(at.xyz, at.xyz, at.xy, at, at.x, 0u), 1.0); }}
",
        cut("struct UltraParams {", "@if(BINDLESS)"), NOISE, cut("/// What the surface looks like", "/// Bends geometry"),
        own("functions", &m.functions), own("vertex", &m.vertex), own("surface", &m.surface), own("light", &m.light)
    );
    crate::gpu::validate(&src)
}

pub fn create(world: &mut World, name: &str, spec: &MatSpec) -> Mat {
    let src = spec.shader_source();
    let shader = crate::gpu::hash(&src);
    if pooled(shader).is_none() {
        let clean: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let h = world.resource_mut::<Assets<Shader>>().add(Shader::from_wesl(src, format!("ultra/material_{clean}_{shader:x}.wesl")));
        POOL.write().unwrap_or_else(|e| e.into_inner()).insert(shader, h);
    }
    let t = |i: usize| spec.textures.get(i).map(|t| t.1.clone());
    macro_rules! ext {
        ($t:ident) => {
            $t { params: spec.params(), wrap: Some(WRAP), edge: Some(EDGE), t0: spec.maps.albedo.clone(), t1: spec.maps.normal.clone(), t2: spec.maps.orm.clone(), t3: spec.maps.emissive.clone(), t4: t(0), t5: t(1), t6: t(2), t7: t(3), t8: t(4), t9: t(5), t10: t(6), t11: t(7), alpha: spec.alpha(), key: spec.key(shader) }
        };
    }
    if spec.moves_vertices() {
        Mat::Warp(world.resource_mut::<Assets<WarpMat>>().add(ext!(WarpMat)))
    } else {
        Mat::Solid(world.resource_mut::<Assets<SolidMat>>().add(ext!(SolidMat)))
    }
}

/// Edits a live material's uniforms without rebuilding it.
pub fn edit(world: &mut World, m: &Mat, f: impl FnOnce(&mut UltraParams)) {
    match m {
        Mat::Solid(h) => if let Some(mut m) = world.resource_mut::<Assets<SolidMat>>().get_mut(h) { f(&mut m.params) },
        Mat::Warp(h) => if let Some(mut m) = world.resource_mut::<Assets<WarpMat>>().get_mut(h) { f(&mut m.params) },
    }
}

pub fn params(world: &World, m: &Mat) -> Option<UltraParams> {
    match m {
        Mat::Solid(h) => world.resource::<Assets<SolidMat>>().get(h).map(|m| m.params.clone()),
        Mat::Warp(h) => world.resource::<Assets<WarpMat>>().get(h).map(|m| m.params.clone()),
    }
}

/// How textures on surfaces are read.
pub fn sampler(mode: ImageAddressMode) -> ImageSamplerDescriptor {
    ImageSamplerDescriptor { address_mode_u: mode, address_mode_v: mode, mag_filter: ImageFilterMode::Linear, min_filter: ImageFilterMode::Linear, mipmap_filter: ImageFilterMode::Linear, anisotropy_clamp: 16, ..default() }
}

pub struct UltraMaterialPlugin;
impl Plugin for UltraMaterialPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<SolidMat>::default());
        app.add_plugins(MaterialPlugin::<WarpMat>::default());
        for (h, mode) in [(WRAP, ImageAddressMode::Repeat), (EDGE, ImageAddressMode::ClampToEdge)] {
            let mut i = Image::default();
            i.sampler = ImageSampler::Descriptor(sampler(mode));
            let _ = app.world_mut().resource_mut::<Assets<Image>>().insert(&h, i);
        }
        let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(&PLACEHOLDER, Shader::from_wesl("// replaced during specialization", "ultra/placeholder.wesl"));
    }
}
