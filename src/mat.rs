//! Materials: physically based shading plus arbitrary WGSL in the vertex, surface and light stages.
use crate::tex::{NOISE, TexSet, swizzle};
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline};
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
    pub user: [Vec4; MAX_UNIFORMS],
}

/// Identifies a material's shader by source hash. Keys must be plain data, so the handle itself
/// lives in [`POOL`].
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct UltraKey {
    shader: u64,
}

/// Materials with identical code share one shader, and therefore pipelines and batches.
static POOL: LazyLock<RwLock<HashMap<u64, Handle<Shader>>>> = LazyLock::new(Default::default);

fn pooled(key: u64) -> Option<Handle<Shader>> {
    POOL.read().unwrap_or_else(|e| e.into_inner()).get(&key).cloned()
}

/// `Solid` never moves vertices, which lets the renderer merge its depth and shadow draws across
/// materials. `Warp` runs the material's vertex code in every pass.
macro_rules! extension {
    ($name:ident, $warp:expr, $prepass:expr) => {
        #[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
        #[data(50, UltraParams, binding_array(101))]
        #[bindless(index_table(range(50..68), binding(100)))]
        #[bind_group_data(UltraKey)]
        pub struct $name {
            pub params: UltraParams,
            #[texture(51)]
            #[sampler(52)]
            pub t0: Option<Handle<Image>>,
            #[texture(53)]
            #[sampler(54)]
            pub t1: Option<Handle<Image>>,
            #[texture(55)]
            #[sampler(56)]
            pub t2: Option<Handle<Image>>,
            #[texture(57)]
            #[sampler(58)]
            pub t3: Option<Handle<Image>>,
            #[texture(59)]
            #[sampler(60)]
            pub t4: Option<Handle<Image>>,
            #[texture(61)]
            pub t5: Option<Handle<Image>>,
            #[texture(62)]
            pub t6: Option<Handle<Image>>,
            #[texture(63)]
            pub t7: Option<Handle<Image>>,
            #[texture(64)]
            pub t8: Option<Handle<Image>>,
            #[texture(65)]
            pub t9: Option<Handle<Image>>,
            #[texture(66)]
            pub t10: Option<Handle<Image>>,
            #[texture(67)]
            pub t11: Option<Handle<Image>>,
            pub shader: u64,
        }
        impl From<&$name> for UltraParams {
            fn from(e: &$name) -> Self {
                e.params
            }
        }
        impl From<&$name> for UltraKey {
            fn from(e: &$name) -> Self {
                UltraKey { shader: e.shader }
            }
        }
        impl MaterialExtension for $name {
            fn vertex_shader() -> ShaderRef {
                $prepass
            }
            fn fragment_shader() -> ShaderRef {
                PLACEHOLDER.into()
            }
            fn prepass_vertex_shader() -> ShaderRef {
                $prepass
            }
            fn prepass_fragment_shader() -> ShaderRef {
                PLACEHOLDER.into()
            }
            fn specialize(_: &MaterialExtensionPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, key: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
                let data = key.bind_group_data;
                let Some(s) = pooled(data.shader) else { return Ok(()) };
                // Materials that stay put use the engine's own vertex stage, so their depth matches the
                // depth pass to the last bit.
                if $warp {
                    d.vertex.shader = s.clone();
                }
                if let Some(f) = &mut d.fragment {
                    f.shader = s.clone();
                }
                Ok(())
            }
        }
    };
}

/// Swapped for the material's own shader in `specialize`; only its presence matters.
pub const PLACEHOLDER: Handle<Shader> = bevy::asset::uuid_handle!("5b0c0f0e-6d2a-4a52-9f0b-3b2f0a5f7c11");

extension!(SolidExt, false, ShaderRef::Default);
extension!(WarpExt, true, PLACEHOLDER.into());
pub type SolidMat = ExtendedMaterial<StandardMaterial, SolidExt>;
pub type WarpMat = ExtendedMaterial<StandardMaterial, WarpExt>;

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
    pub textures: Vec<(String, Handle<Image>)>,
    pub uniforms: Vec<(String, Vec4, u8)>,
    pub vertex: String,
    pub surface: String,
    pub light: String,
    pub functions: String,
}

impl Default for MatSpec {
    fn default() -> Self {
        MatSpec {
            color: Vec4::ONE, rough: 0.7, metal: 0.0, normal: 1.0, ao: 1.0, size: 1.0, triplanar: false, parallax: 0.0, untile: 0.0, emissive: Vec3::ZERO, wind: 0.0,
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
        // With texture maps the material's own roughness and metalness act as multipliers.
        UltraParams { base: self.color, surf: vec4(self.rough, self.metal, self.normal, self.ao), map: vec4(self.size, self.triplanar as u32 as f32, self.parallax, self.untile), emissive: self.emissive.extend(self.wind), flags: uvec4(flags, self.unlit as u32, 0, 0), user }
    }

    fn base(&self) -> StandardMaterial {
        StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::from_vec4(self.color)),
            perceptual_roughness: self.rough.clamp(0.03, 1.0),
            metallic: self.metal,
            reflectance: self.reflectance,
            clearcoat: self.clearcoat,
            clearcoat_perceptual_roughness: self.clearcoat_rough,
            specular_transmission: self.transmission,
            diffuse_transmission: self.subsurface,
            thickness: self.thickness,
            ior: self.ior,
            attenuation_color: self.absorb.map_or(Color::WHITE, |a| Color::linear_rgb(a.0.x, a.0.y, a.0.z)),
            attenuation_distance: self.absorb.map_or(f32::INFINITY, |a| a.1),
            anisotropy_strength: self.anisotropy,
            anisotropy_rotation: self.anisotropy_angle.to_radians(),
            double_sided: self.double_sided,
            cull_mode: if self.double_sided { None } else { self.cull },
            unlit: self.unlit,
            fog_enabled: self.fog,
            depth_bias: self.depth_bias,
            alpha_mode: match self.blend {
                Blend::Opaque => AlphaMode::Opaque,
                Blend::Clip => AlphaMode::Mask(0.5),
                Blend::Alpha => AlphaMode::Blend,
                Blend::Add => AlphaMode::Add,
                Blend::Multiply => AlphaMode::Multiply,
                Blend::Premultiplied => AlphaMode::Premultiplied,
            },
            ..Default::default()
        }
    }

    pub fn shader_source(&self) -> String {
        let mut samplers = String::new();
        let names = ["tex0", "tex1", "tex2", "tex3"].into_iter().map(String::from).chain(self.textures.iter().map(|t| t.0.clone()));
        for (i, n) in names.enumerate() {
            // Extra textures share the first one's sampler, keeping within sampler limits everywhere.
            let k = i.min(4);
            samplers += &format!(
                "fn {n}(uv: vec2<f32>) -> vec4<f32> {{\n@if(BINDLESS)\n    return textureSampleBias(bindless_textures_2d[ultra_indices[g_slot].T{i}], bindless_samplers_filtering[ultra_indices[g_slot].S{k}], uv, view.mip_bias);\n@if(!BINDLESS)\n    return textureSampleBias(ut{i}, us{k}, uv, view.mip_bias);\n}}\nfn {n}_grad(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {{\n@if(BINDLESS)\n    return textureSampleGrad(bindless_textures_2d[ultra_indices[g_slot].T{i}], bindless_samplers_filtering[ultra_indices[g_slot].S{k}], uv, dx, dy);\n@if(!BINDLESS)\n    return textureSampleGrad(ut{i}, us{k}, uv, dx, dy);\n}}\nfn {n}_lod(uv: vec2<f32>, lod: f32) -> vec4<f32> {{\n@if(BINDLESS)\n    return textureSampleLevel(bindless_textures_2d[ultra_indices[g_slot].T{i}], bindless_samplers_filtering[ultra_indices[g_slot].S{k}], uv, lod);\n@if(!BINDLESS)\n    return textureSampleLevel(ut{i}, us{k}, uv, lod);\n}}\n"
            );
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
            $t { params: spec.params(), t0: spec.maps.albedo.clone(), t1: spec.maps.normal.clone(), t2: spec.maps.orm.clone(), t3: spec.maps.emissive.clone(), t4: t(0), t5: t(1), t6: t(2), t7: t(3), t8: t(4), t9: t(5), t10: t(6), t11: t(7), shader }
        };
    }
    if spec.moves_vertices() {
        Mat::Warp(world.resource_mut::<Assets<WarpMat>>().add(ExtendedMaterial { base: spec.base(), extension: ext!(WarpExt) }))
    } else {
        Mat::Solid(world.resource_mut::<Assets<SolidMat>>().add(ExtendedMaterial { base: spec.base(), extension: ext!(SolidExt) }))
    }
}

/// Edits a live material's uniforms without rebuilding it.
pub fn edit(world: &mut World, m: &Mat, f: impl FnOnce(&mut StandardMaterial, &mut UltraParams)) {
    match m {
        Mat::Solid(h) => if let Some(mut m) = world.resource_mut::<Assets<SolidMat>>().get_mut(h) { let m = &mut *m; f(&mut m.base, &mut m.extension.params) },
        Mat::Warp(h) => if let Some(mut m) = world.resource_mut::<Assets<WarpMat>>().get_mut(h) { let m = &mut *m; f(&mut m.base, &mut m.extension.params) },
    }
}

pub struct UltraMaterialPlugin;
impl Plugin for UltraMaterialPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<SolidMat>::default());
        app.add_plugins(MaterialPlugin::<WarpMat>::default());
        let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(&PLACEHOLDER, Shader::from_wesl("// replaced during specialization", "ultra/placeholder.wesl"));
    }
}
