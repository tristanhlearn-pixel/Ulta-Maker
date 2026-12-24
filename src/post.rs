//! Fullscreen effects written in WGSL by games, plus the engine's own final colour grade.
use crate::tex::{NOISE, swizzle};
use bevy::core_pipeline::{FullscreenShader, prepass::ViewPrepassTextures, schedule::{Core3d, Core3dSystems}, tonemapping::tonemapping};
use bevy::ecs::system::Local;
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{sampler, texture_2d, texture_depth_2d, uniform_buffer_sized};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::texture::{FallbackImage, GpuImage};
use bevy::render::view::{ExtractedView, ViewTarget};
use bevy::render::{Extract, ExtractSchedule, RenderApp};
use std::collections::HashMap;

pub const MAX_TEXTURES: usize = 2;
const UNIFORM_SIZE: u64 = 64 * 2 + 16 * 4 + 16 * 16;

#[derive(Clone, Debug)]
pub struct Effect {
    pub name: String,
    /// Before tone mapping (scene light, unbounded) or after (final colours, 0..1).
    pub hdr: bool,
    pub order: f32,
    /// Below 1 it is drawn on a smaller picture of its own and then laid over the image.
    pub scale: f32,
    pub shader: Handle<Shader>,
    pub uniforms: Vec<(String, Vec4, u8)>,
    pub textures: Vec<Handle<Image>>,
}

#[derive(Resource, Clone, Default)]
pub struct Effects {
    pub list: Vec<Effect>,
    time: f32,
    /// Direction to the sun and its light, for effects that need them.
    sun: [Vec4; 2],
    frame: u32,
    lay: Handle<Shader>,
}

pub fn source(code: &str, functions: &str, uniforms: &[(String, Vec4, u8)], textures: &[String], layer: bool) -> String {
    let (start, end) = if layer { ("var color = vec3<f32>(0.0); var alpha = 0.0;", "vec4<f32>(color, clamp(alpha, 0.0, 1.0))") } else { ("var color = scene(uv);", "vec4<f32>(color, 1.0)") };
    let u: String = uniforms.iter().enumerate().map(|(i, u)| format!("    let {} = F.user[{i}]{};\n", u.0, swizzle(u.2))).collect();
    let t: String = textures.iter().enumerate().map(|(i, n)| format!("fn {n}(uv: vec2<f32>) -> vec4<f32> {{ return textureSampleLevel(fx_t{i}, fx_s, uv, 0.0); }}\n")).collect();
    format!(
        "struct Fx {{ world_from_clip: mat4x4<f32>, clip_from_world: mat4x4<f32>, cam: vec4<f32>, size: vec4<f32>, sun: vec4<f32>, sun_light: vec4<f32>, user: array<vec4<f32>, 16> }};
@group(0) @binding(0) var fx_src: texture_2d<f32>;
@group(0) @binding(1) var fx_s: sampler;
@group(0) @binding(2) var<uniform> F: Fx;
@group(0) @binding(3) var fx_depth: texture_depth_2d;
@group(0) @binding(4) var fx_normal: texture_2d<f32>;
@group(0) @binding(5) var fx_t0: texture_2d<f32>;
@group(0) @binding(6) var fx_t1: texture_2d<f32>;
{NOISE}
{t}
/// The image so far.
fn scene(uv: vec2<f32>) -> vec3<f32> {{ return textureSampleLevel(fx_src, fx_s, uv, 0.0).rgb; }}
fn raw_depth(uv: vec2<f32>) -> f32 {{ let d = vec2<f32>(textureDimensions(fx_depth)); return textureLoad(fx_depth, vec2<i32>(clamp(uv, vec2<f32>(0.0), vec2<f32>(0.9999)) * d), 0); }}
/// World position of what is visible at uv.
fn world_at(uv: vec2<f32>) -> vec3<f32> {{ let p = F.world_from_clip * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, max(raw_depth(uv), 1e-7), 1.0); return p.xyz / p.w; }}
/// Distance from the camera in metres; very large for sky.
fn depth_at(uv: vec2<f32>) -> f32 {{ if raw_depth(uv) <= 0.0 {{ return 1e6; }} return distance(world_at(uv), F.cam.xyz); }}
fn normal_at(uv: vec2<f32>) -> vec3<f32> {{ let d = vec2<f32>(textureDimensions(fx_normal)); return normalize(textureLoad(fx_normal, vec2<i32>(clamp(uv, vec2<f32>(0.0), vec2<f32>(0.9999)) * d), 0).xyz * 2.0 - 1.0); }}
/// Screen position of a world point: xy = uv, z > 0 when in front of the camera.
fn project(p: vec3<f32>) -> vec3<f32> {{ let c = F.clip_from_world * vec4<f32>(p, 1.0); return vec3<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5, c.w); }}
{}
@fragment
fn fragment(@builtin(position) frag: vec4<f32>, @location(0) uv_in: vec2<f32>) -> @location(0) vec4<f32> {{
    let uv = uv_in; let px = frag.xy; let size = F.size.xy; let time = F.cam.w;
    let texel = 1.0 / size; let frame = F.size.z; let sun_dir = F.sun.xyz; let sun_light = F.sun_light.rgb;
    {start}
    {{
{u}    {{
{}
    }}
    }}
    return {end};
}}
",
        crate::gpu::own("functions", functions), crate::gpu::own("code", code)
    )
}

/// Contrast that never clips, saturation, split toning and film grain, in display space.
pub const GRADE: &str = "
    var x = pow(max(color, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    x = x * gain.rgb + lift.rgb * (1.0 - x);
    let lo = 0.5 * pow(2.0 * clamp(x, vec3<f32>(0.0), vec3<f32>(0.5)), vec3<f32>(tone.x));
    let hi = 1.0 - 0.5 * pow(2.0 * (1.0 - clamp(x, vec3<f32>(0.5), vec3<f32>(1.0))), vec3<f32>(tone.x));
    x = select(hi, lo, x < vec3<f32>(0.5));
    x = max(mix(vec3<f32>(luma(x)), x, tone.y), vec3<f32>(0.0));
    let g = hash33(vec3<f32>(px, floor(time * 24.0))).x - 0.5;
    x += g * tone.z * (1.0 - 0.6 * luma(x));
    color = pow(max(x, vec3<f32>(0.0)), vec3<f32>(2.2));
";

/// Lays a smaller picture over the image. Its pixels only blend with those at a similar distance, so what
/// lies behind does not bleed around things in front.
const LAY: &str = "
    let n = vec2<f32>(textureDimensions(fx_t0)); let q = uv * n; let b = floor(q); let f = q - b - 0.5; let here = min(depth_at(uv), 50000.0);
    var sum = vec4<f32>(0.0); var all = 0.0;
    // Three by three, so the grain of few samples evens out.
    for (var k = 0; k < 9; k++) {
        let o = vec2<f32>(vec2<i32>(k % 3, k / 3)) - 1.0; let at = clamp(b + o, vec2<f32>(0.0), n - 1.0);
        let d = max(1.5 - abs(o - f), vec2<f32>(0.0)); let w = d.x * d.y / (0.002 + abs(min(depth_at((at + 0.5) / n), 50000.0) - here) / here);
        sum += textureLoad(fx_t0, vec2<i32>(at), 0) * w; all += w;
    }
    sum /= max(all, 1e-6);
    color = color * (1.0 - sum.a) + sum.rgb;
";

pub fn plugin(app: &mut App) {
    app.init_resource::<Effects>().add_systems(PostUpdate, |t: Res<Time>, env: Res<crate::env::EnvState>, mut e: ResMut<Effects>| {
        e.time = t.elapsed_secs_wrapped();
        e.frame = e.frame.wrapping_add(1) % 64;
        e.sun = [env.env.sun_dir().extend(0.0), (env.env.sun_color * env.env.sun_intensity * crate::gi::unit() * std::f32::consts::PI).extend(0.0)];
    }).add_systems(Startup, |mut a: ResMut<Assets<Shader>>, mut e: ResMut<Effects>| e.lay = a.add(Shader::from_wgsl(source(LAY, "", &[], &["small".into()], false), "ultra/effect_lay.wgsl")));
    let Some(r) = app.get_sub_app_mut(RenderApp) else { return };
    r.init_resource::<Effects>()
        .init_resource::<Pipes>()
        .add_systems(ExtractSchedule, |e: Extract<Option<Res<Effects>>>, mut out: ResMut<Effects>| {
            if let Some(e) = e.as_ref() {
                *out = (**e).clone();
            }
        })
        .add_systems(Core3d, draw::<true>.in_set(Core3dSystems::PostProcess).before(tonemapping))
        .add_systems(Core3d, draw::<false>.in_set(Core3dSystems::PostProcess).after(tonemapping));
}

#[derive(Resource, Default)]
struct Pipes {
    ids: std::sync::Mutex<HashMap<(AssetId<Shader>, TextureFormat), CachedRenderPipelineId>>,
}

fn layout() -> BindGroupLayoutDescriptor {
    let tex = || texture_2d(TextureSampleType::Float { filterable: true });
    BindGroupLayoutDescriptor::new(
        "ultra_effect",
        &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (tex(), sampler(SamplerBindingType::Filtering), uniform_buffer_sized(false, std::num::NonZero::new(UNIFORM_SIZE)), texture_depth_2d(), tex(), tex(), tex())),
    )
}

#[allow(clippy::too_many_arguments)]
fn draw<const HDR: bool>(view: ViewQuery<(&ExtractedView, &ViewTarget, Option<&ViewPrepassTextures>)>, fx: Res<Effects>, pipes: Res<Pipes>, cache: Res<PipelineCache>, full: Res<FullscreenShader>, device: Res<RenderDevice>, images: Res<RenderAssets<GpuImage>>, fallback: Res<FallbackImage>, mut samp: Local<Option<Sampler>>, mut small: ResMut<bevy::render::texture::TextureCache>, mut ctx: RenderContext) {
    let (view, target, prepass) = view.into_inner();
    // Depth and normals come from the prepass; multisampled ones cannot be bound here.
    let Some((depth, normal)) = prepass.and_then(|p| Some((p.depth_only_view()?, p.normal_view()?))) else { return };
    let format = target.main_texture_format();
    let samp = samp.get_or_insert_with(|| device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..default() }));
    let mut ids = pipes.ids.lock().unwrap_or_else(|e| e.into_inner());
    for e in fx.list.iter().filter(|e| e.hdr == HDR) {
        let mut pipe = |shader: &Handle<Shader>, format: TextureFormat| *ids.entry((shader.id(), format)).or_insert_with(|| {
            cache.queue_render_pipeline(RenderPipelineDescriptor {
                label: Some("ultra_effect".into()),
                layout: vec![layout()],
                vertex: full.to_vertex_state(),
                fragment: Some(FragmentState { shader: shader.clone(), targets: vec![Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })], ..default() }),
                ..default()
            })
        });
        let layer = e.scale < 1.0;
        let id = pipe(&e.shader, if layer { TextureFormat::Rgba16Float } else { format });
        let over = layer.then(|| pipe(&fx.lay, format));
        let Some(pipeline) = cache.get_render_pipeline(id) else { continue };
        let over = match over { Some(o) => match cache.get_render_pipeline(o) { Some(p) => Some(p), None => continue }, None => None };
        let full_size = vec2(view.viewport.z as f32, view.viewport.w as f32);
        let size = if layer { (full_size * e.scale).ceil().max(Vec2::ONE) } else { full_size };
        let world = view.world_from_view.to_matrix();
        let clip = view.clip_from_view * world.inverse();
        let mut u: Vec<f32> = Vec::with_capacity(UNIFORM_SIZE as usize / 4);
        u.extend(clip.inverse().to_cols_array());
        u.extend(clip.to_cols_array());
        u.extend(view.world_from_view.translation().extend(fx.time).to_array());
        u.extend([size.x, size.y, fx.frame as f32, 0.0]);
        u.extend(fx.sun.iter().flat_map(|v| v.to_array()));
        for i in 0..16 {
            u.extend(e.uniforms.get(i).map_or(Vec4::ZERO, |v| v.1).to_array());
        }
        let buffer = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("ultra_effect"), contents: bytemuck::cast_slice(&u), usage: BufferUsages::UNIFORM });
        let tex = |i: usize| e.textures.get(i).and_then(|h| images.get(h)).map_or(&fallback.d2.texture_view, |g| &g.texture_view);
        if let Some(over) = over {
            let t = small.get(&device, TextureDescriptor { label: Some("ultra_layer"), size: Extent3d { width: size.x as u32, height: size.y as u32, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: TextureFormat::Rgba16Float, usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING, view_formats: &[] });
            for (pipeline, source, first, to) in [(pipeline, target.main_texture_view(), tex(0), None), (over, target.main_texture_view(), &t.default_view, Some(()))] {
                let post = to.map(|_| target.post_process_write());
                let source = post.as_ref().map_or(source, |p| p.source);
                let group = device.create_bind_group("ultra_layer", &cache.get_bind_group_layout(&layout()), &BindGroupEntries::sequential((source, &*samp, buffer.as_entire_binding(), depth, normal, first, tex(1))));
                let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor { label: Some("ultra_layer"), color_attachments: &[Some(RenderPassColorAttachment { view: post.as_ref().map_or(&t.default_view, |p| p.destination), depth_slice: None, resolve_target: None, ops: Operations::default() })], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &group, &[]);
                pass.draw(0..3, 0..1);
            }
            continue;
        }
        let post = target.post_process_write();
        let group = device.create_bind_group("ultra_effect", &cache.get_bind_group_layout(&layout()), &BindGroupEntries::sequential((post.source, &*samp, buffer.as_entire_binding(), depth, normal, tex(0), tex(1))));
        let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("ultra_effect"),
            color_attachments: &[Some(RenderPassColorAttachment { view: post.destination, depth_slice: None, resolve_target: None, ops: Operations::default() })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// Adds or replaces an effect, reporting shader mistakes immediately.
#[allow(clippy::too_many_arguments)]
pub fn set(world: &mut World, name: &str, hdr: bool, order: f32, scale: f32, code: &str, functions: &str, uniforms: Vec<(String, Vec4, u8)>, textures: Vec<(String, Handle<Image>)>) -> Result<(), String> {
    let names: Vec<String> = textures.iter().map(|t| t.0.clone()).collect();
    let src = source(code, functions, &uniforms, &names, scale < 1.0);
    crate::gpu::validate(&src)?;
    let shader = world.resource_mut::<Assets<Shader>>().add(Shader::from_wgsl(src, format!("ultra/effect_{name}.wgsl")));
    let mut fx = world.resource_mut::<Effects>();
    fx.list.retain(|e| e.name != name);
    fx.list.push(Effect { name: name.into(), hdr, order, scale, shader, uniforms, textures: textures.into_iter().map(|t| t.1).collect() });
    fx.list.sort_by(|a, b| a.order.total_cmp(&b.order));
    Ok(())
}
