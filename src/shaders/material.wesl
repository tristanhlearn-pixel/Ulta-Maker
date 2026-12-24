// Template for every Ultra material. The engine fills in the marked slots with the material's own code.
import bevy_pbr::render::{
    mesh_functions, skinning,
    mesh_bindings::mesh,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
    pbr_types, pbr_functions,
};
import bevy_pbr::decal::clustered::apply_decals;
import bevy_render::bindless::{bindless_samplers_filtering, bindless_textures_2d};
import bevy_render::globals::Globals;

@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
import bevy_pbr::prepass::io::FragmentOutput;
@if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
import bevy_pbr::render::pbr_prepass_functions::calculate_motion_vector;
@if(!PREPASS_PIPELINE)
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex};
@if(!PREPASS_PIPELINE)
import bevy_pbr::render::mesh_view_bindings::globals as view_globals;
@if(!PREPASS_PIPELINE && ULTRA_WEATHER)
import bevy_pbr::render::mesh_view_bindings::lights;
@if(!PREPASS_PIPELINE)
import bevy_pbr::render::pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing};
@if(!PREPASS_PIPELINE && SCREEN_SPACE_AMBIENT_OCCLUSION)
import bevy_pbr::render::mesh_view_bindings::screen_space_ambient_occlusion_texture;
@if(!PREPASS_PIPELINE && SCREEN_SPACE_AMBIENT_OCCLUSION)
import bevy_pbr::ssao::utils::ssao_multibounce;
@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;
@if(!PREPASS_PIPELINE && DEPTH_PREPASS)
import bevy_pbr::prepass::utils::prepass_depth;
@if(!PREPASS_PIPELINE && DEPTH_PREPASS)
import bevy_pbr::render::view_transformations::depth_ndc_to_view_z;

@if(!PREPASS_PIPELINE && IRRADIANCE_VOLUME)
import bevy_pbr::render::mesh_view_bindings::{irradiance_volumes, irradiance_volume, irradiance_volume_sampler, light_probes};
@if(!PREPASS_PIPELINE && VIEW_TRANSMISSION_TEXTURE)
import bevy_pbr::render::mesh_view_bindings::{view_transmission_texture, view_transmission_sampler};

@if(PREPASS_PIPELINE)
@group(0) @binding(1) var<uniform> prepass_globals: Globals;

struct UltraParams {
    base: vec4<f32>,      // colour, alpha
    surf: vec4<f32>,      // roughness, metallic, normal strength, ao strength
    map: vec4<f32>,       // texture size (m), triplanar, parallax depth (m), anti-tiling
    emissive: vec4<f32>,  // colour, wind
    flags: vec4<u32>,     // which maps exist, unlit, screen-door fade, Bevy's material flags
    absorb: vec4<f32>,    // colour light turns inside, over which distance
    more: vec4<f32>,      // refraction index, anisotropy, its direction
    user: array<vec4<f32>, 16>,
};

@if(BINDLESS) {
struct UltraBindings { data: u32, wrap_image: u32, wrap: u32, edge_image: u32, edge: u32, T0: u32, T1: u32, T2: u32, T3: u32, T4: u32, T5: u32, T6: u32, T7: u32, T8: u32, T9: u32, T10: u32, T11: u32 };
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<storage> ultra_indices: array<UltraBindings>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<storage> ultra_array: array<UltraParams>;
}
@if(!BINDLESS) {
@group(constants::MATERIAL_BIND_GROUP) @binding(50) var<uniform> ultra_params: UltraParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(52) var us_wrap: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(54) var us_edge: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(55) var ut0: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(56) var ut1: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(57) var ut2: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(58) var ut3: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(59) var ut4: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(60) var ut5: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(61) var ut6: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(62) var ut7: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(63) var ut8: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(64) var ut9: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(65) var ut10: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(66) var ut11: texture_2d<f32>;
}

var<private> g_slot: u32;
var<private> g_time: f32;
/// Turns directions of the pattern into those of the world.
var<private> g_frame: mat3x3<f32>;

fn params() -> UltraParams {
@if(BINDLESS)
    return ultra_array[ultra_indices[g_slot].data];
@if(!BINDLESS)
    return ultra_params;
}
fn load_time() -> f32 {
@if(PREPASS_PIPELINE)
    return prepass_globals.time;
@if(!PREPASS_PIPELINE)
    return view_globals.time;
}
fn load_dt() -> f32 {
@if(PREPASS_PIPELINE)
    return prepass_globals.delta_time;
@if(!PREPASS_PIPELINE)
    return view_globals.delta_time;
}

//@SAMPLERS

//@NOISE

/// What the surface looks like at this pixel. The `surface` hook edits this.
struct Surf {
    albedo: vec3<f32>, alpha: f32,
    normal: vec3<f32>, rough: f32,
    emissive: vec3<f32>, metal: f32,
    ao: f32, height: f32, reflectance: f32, clearcoat: f32,
    clearcoatRough: f32, transmission: f32, subsurface: f32, thickness: f32,
    unlit: bool,
    /// Light from behind that shows through as it is, such as what `scene` returns.
    through: vec3<f32>,
};
/// Where this pixel is. Read-only inputs for hooks.
struct Ctx {
    wpos: vec3<f32>, time: f32,
    wnormal: vec3<f32>, dist: f32,
    /// Where the pattern is sampled, in metres, and the direction the surface has there: the same as
    /// the two above, or measured from the object so that the pattern goes where it goes.
    pos: vec3<f32>, nrm: vec3<f32>,
    view: vec3<f32>, ao: f32,
    uv: vec2<f32>, edge: f32, front: bool,
    color: vec4<f32>,
    frag: vec4<f32>,
    tag: u32,
};

/// Bends geometry in the wind; `amount` is the tip sway in metres per metre of height.
fn wind_sway(p: vec3<f32>, origin: vec3<f32>, t: f32, amount: f32) -> vec3<f32> {
    let h = max(p.y - origin.y, 0.0);
    let gust = 0.6 + 0.4 * sin(t * 0.7 + origin.x * 0.05 + origin.z * 0.04);
    let sway = vec2<f32>(sin(t * 1.3 + origin.x * 0.35 + origin.z * 0.2), cos(t * 1.1 + origin.z * 0.3)) * 0.5 + vec2<f32>(0.6, 0.3);
    let flutter = sin(t * 7.0 + p.x * 3.0 + p.z * 4.0) * 0.08;
    let k = amount * gust * h * h / (h + 1.5);
    return p + vec3<f32>(sway.x * k + flutter * k, -k * k * 0.25 / max(h, 0.1), sway.y * k + flutter * k);
}

/// Metres between this surface and whatever is visible behind it along the view ray; for water,
/// glass and force fields. Returns 1000 where nothing is known.
fn behind(c: Ctx) -> f32 {
@if(!PREPASS_PIPELINE && DEPTH_PREPASS) {
    let scene = depth_ndc_to_view_z(max(prepass_depth(c.frag, 0u), 1e-7));
    let here = depth_ndc_to_view_z(c.frag.z);
    // Along the ray, not straight ahead.
    return (here - scene) * c.dist / max(-here, 0.001);
}
    return 1000.0;
}

/// The picture behind this surface, for heat haze, force fields, cloaks and refraction. `offset` bends
/// it, in screen heights; `blur` runs from 0 to 1. Colours are final: use them with `s.unlit = true`.
fn scene(c: Ctx, offset: vec2<f32>, blur: f32) -> vec3<f32> {
@if(!PREPASS_PIPELINE && VIEW_TRANSMISSION_TEXTURE) {
    let size = view.viewport.zw;
    let uv = clamp((c.frag.xy - view.viewport.xy) / size + offset * vec2<f32>(size.y / size.x, -1.0), vec2<f32>(0.001), vec2<f32>(0.999));
    if blur <= 0.0 { return textureSampleLevel(view_transmission_texture, view_transmission_sampler, uv, 0.0).rgb; }
    // Rings of samples, turned per pixel so that the steps between them dissolve into fine grain.
    var sum = vec3<f32>(0.0);
    let turn = rot2(hash21(c.frag.xy) * TAU);
    for (var i = 0; i < 12; i++) {
        let a = f32(i) * 2.39996; let r = sqrt((f32(i) + 0.5) / 12.0) * blur * 0.05;
        let o = turn * vec2<f32>(cos(a), sin(a)) * r;
        sum += textureSampleLevel(view_transmission_texture, view_transmission_sampler, clamp(uv + o * vec2<f32>(size.y / size.x, 1.0), vec2<f32>(0.001), vec2<f32>(0.999)), 0.0).rgb;
    }
    return sum / 12.0;
}
    return vec3<f32>(0.0);
}

//@FUNCTIONS

fn deform(p0: vec3<f32>, n0: ptr<function, vec3<f32>>, lp: vec3<f32>, origin: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, mask_io: ptr<function, vec2<f32>>, time: f32, tag: u32) -> vec3<f32> {
    var p = p0;
    var n = *n0;
    var mask = *mask_io;
    let U = params();
    if U.emissive.w != 0.0 { p = wind_sway(p, origin, time, U.emissive.w); }
    {
        //@USER_VERTEX
        //@VERTEX
    }
    *n0 = n;
    *mask_io = mask;
    return p;
}

@vertex
fn vertex(v_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let inst = v_in.instance_index;
    var v = decompress_vertex(v_in, inst);
    g_slot = mesh[inst].material_and_lightmap_bind_group_slot & 0xffffu;
    let tag = mesh[inst].tag;
    let world = mesh_functions::get_world_from_local(inst);
@if(SKINNED)
    let model = skinning::skin_model(v.joint_indices, v.joint_weights, inst);
@if(!SKINNED)
    let model = world;
    var n = vec3<f32>(0.0, 1.0, 0.0);
@if(VERTEX_NORMALS && SKINNED)
    n = skinning::skin_normals(model, v.normal);
@if(VERTEX_NORMALS && !SKINNED)
    n = mesh_functions::mesh_normal_local_to_world(v.normal, inst);
    var uv = vec2<f32>(0.0);
@if(VERTEX_UVS_A)
    uv = v.uv;
    var color = vec4<f32>(1.0);
@if(VERTEX_COLORS)
    color = v.color;
    var mask = vec2<f32>(1.0, 0.5);
@if(VERTEX_UVS_B)
    mask = v.uv_b;
    var prev_mask = mask;
    let t = load_time();
    g_time = t;
    let w = mesh_functions::mesh_position_local_to_world(model, vec4<f32>(v.position, 1.0));
    let p = deform(w.xyz, &n, v.position, world[3].xyz, uv, color, &mask, t, tag);
    out.world_position = vec4<f32>(p, 1.0);
    out.position = position_world_to_clip(p);
@if(PREPASS_PIPELINE && UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
@if(VERTEX_UVS_A)
    out.uv = uv;
@if(VERTEX_UVS_B)
    out.uv_b = mask;
@if(VERTEX_COLORS)
    out.color = color;
@if(!PREPASS_PIPELINE)
    out.world_normal = n;
@if(PREPASS_PIPELINE && NORMAL_PREPASS_OR_DEFERRED_PREPASS)
    out.world_normal = n;
@if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS) {
@if(SKINNED && HAS_PREVIOUS_SKIN)
    let prev_model = skinning::skin_prev_model(v.joint_indices, v.joint_weights, inst);
@if(!(SKINNED && HAS_PREVIOUS_SKIN))
    let prev_model = mesh_functions::get_previous_world_from_local(inst);
    var pn = n;
    let pw = mesh_functions::mesh_position_local_to_world(prev_model, vec4<f32>(v.position, 1.0));
    out.previous_world_position = vec4<f32>(deform(pw.xyz, &pn, v.position, mesh_functions::get_previous_world_from_local(inst)[3].xyz, uv, color, &prev_mask, t - load_dt(), tag), 1.0);
}
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = inst;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(inst, world[3]);
    return out;
}

const WHITE_NITS: f32 = 0.0;//@WHITE
struct MapSet { albedo: vec4<f32>, nh: vec4<f32>, orm: vec4<f32>, emissive: vec4<f32> };

fn fetch(uv: vec2<f32>, flags: u32) -> MapSet {
    var m: MapSet;
    m.albedo = vec4<f32>(1.0); m.nh = vec4<f32>(0.5, 0.5, 1.0, 0.5); m.orm = vec4<f32>(1.0, 1.0, 1.0, 1.0); m.emissive = vec4<f32>(1.0);
    if (flags & 1u) != 0u { m.albedo = tex0(uv); }
    if (flags & 2u) != 0u { m.nh = tex1(uv); }
    if (flags & 4u) != 0u { m.orm = tex2(uv); }
    if (flags & 8u) != 0u { m.emissive = tex3(uv); }
    return m;
}
fn mix_maps(a: MapSet, b: MapSet, k: f32) -> MapSet {
    var m: MapSet;
    m.albedo = mix(a.albedo, b.albedo, k); m.nh = mix(a.nh, b.nh, k); m.orm = mix(a.orm, b.orm, k); m.emissive = mix(a.emissive, b.emissive, k);
    return m;
}
/// Breaks up visible repetition by blending two randomly offset copies.
fn fetch_untiled(uv: vec2<f32>, flags: u32, amount: f32) -> MapSet {
    if amount <= 0.0 { return fetch(uv, flags); }
    let k = noise2(uv * 0.37) * 4.0 + 4.0;
    let i = floor(k); let f = fract(k);
    let a = fetch(uv + sin(vec2<f32>(3.0, 7.0) * i), flags);
    let b = fetch(uv + sin(vec2<f32>(3.0, 7.0) * (i + 1.0)), flags);
    // Height-aware blend keeps features whole instead of ghosting.
    return mix_maps(a, b, smoothstep(0.2, 0.8, f - 0.3 * (a.nh.w - b.nh.w)));
}
fn unpack_normal(nh: vec4<f32>, strength: f32) -> vec3<f32> {
    let xy = (nh.xy * 2.0 - 1.0) * strength;
    return normalize(vec3<f32>(xy, max(nh.z * 2.0 - 1.0, 0.05)));
}
/// Tangent frame from screen derivatives, so meshes never need stored tangents.
fn cotangent(N: vec3<f32>, p: vec3<f32>, uv: vec2<f32>) -> mat3x3<f32> {
    let dp1 = dpdx(p); let dp2 = dpdy(p);
    let du1 = dpdx(uv); let du2 = dpdy(uv);
    let a = cross(dp2, N); let b = cross(N, dp1);
    let T = a * du1.x + b * du2.x;
    let B = a * du1.y + b * du2.y;
    let k = inverseSqrt(max(max(dot(T, T), dot(B, B)), 1e-20));
    return mat3x3<f32>(T * k, B * k, N);
}

fn eval_surface(c: Ctx) -> Surf {
    let U = params();
    var s: Surf;
    s.albedo = U.base.rgb * c.color.rgb; s.alpha = U.base.a * c.color.a;
    s.normal = c.wnormal; s.rough = U.surf.x; s.metal = U.surf.y;
    s.emissive = U.emissive.rgb; s.ao = 1.0; s.height = 0.5; s.reflectance = 0.5;
    s.unlit = (U.flags.y & 1u) != 0u;
    //@SURF_DEFAULTS
    let flags = U.flags.x;
    if flags != 0u {
        let scale = 1.0 / max(U.map.x, 0.0001);
        var m: MapSet;
        if U.map.y > 0.0 {
            // Projection from three sides.
            var w = pow(abs(c.nrm), vec3<f32>(6.0)); w /= w.x + w.y + w.z;
            let q = c.pos * scale;
            let sx = select(1.0, -1.0, c.nrm.x < 0.0); let sy = select(1.0, -1.0, c.nrm.y < 0.0); let sz = select(1.0, -1.0, c.nrm.z < 0.0);
            let mx = fetch_untiled(vec2<f32>(-q.z * sx, -q.y), flags, U.map.w);
            let my = fetch_untiled(vec2<f32>(q.x, q.z * sy), flags, U.map.w);
            let mz = fetch_untiled(vec2<f32>(q.x * sz, -q.y), flags, U.map.w);
            w = max(w + vec3<f32>(mx.nh.w, my.nh.w, mz.nh.w) * 0.4 - max(max(w.x + mx.nh.w * 0.4, w.y + my.nh.w * 0.4), w.z + mz.nh.w * 0.4) + 0.2, vec3<f32>(0.0)); w /= w.x + w.y + w.z;
            m.albedo = mx.albedo * w.x + my.albedo * w.y + mz.albedo * w.z;
            m.orm = mx.orm * w.x + my.orm * w.y + mz.orm * w.z;
            m.emissive = mx.emissive * w.x + my.emissive * w.y + mz.emissive * w.z;
            m.nh = mx.nh * w.x + my.nh * w.y + mz.nh * w.z;
            if (flags & 2u) != 0u {
                let nx = unpack_normal(mx.nh, U.surf.z); let ny = unpack_normal(my.nh, U.surf.z); let nz = unpack_normal(mz.nh, U.surf.z);
                let N = c.nrm;
                s.normal = normalize(g_frame * (
                    w.x * vec3<f32>(N.x, N.y - nx.y, N.z - nx.x * sx) +
                    w.y * vec3<f32>(N.x + ny.x, N.y, N.z + ny.y * sy) +
                    w.z * vec3<f32>(N.x + nz.x * sz, N.y - nz.y, N.z)));
            }
        } else {
            var uv = c.uv * scale;
            let tbn = cotangent(c.wnormal, c.wpos, c.uv);
            if U.map.z > 0.0 && (flags & 2u) != 0u {
                // Relief march into the height map.
                let vt = vec3<f32>(dot(c.view, tbn[0]), dot(c.view, tbn[1]), dot(c.view, tbn[2]));
                let fade = sat(1.0 - c.dist / 40.0);
                let step_uv = -vt.xy / max(vt.z, 0.15) * U.map.z * scale * fade / 16.0;
                var h = 1.0; var last = 1.0; var cur = tex1(uv).w;
                for (var i = 0; i < 16 && cur < h; i++) { last = cur - h; h -= 1.0 / 16.0; uv += step_uv; cur = tex1_lod(uv, 0.0).w; }
                let after = cur - h;
                if h < 1.0 { uv -= step_uv * after / max(after - last, 0.0001); }
            }
            m = fetch_untiled(uv, flags, U.map.w);
            if (flags & 2u) != 0u { s.normal = normalize(tbn * unpack_normal(m.nh, U.surf.z)); }
        }
        s.albedo *= m.albedo.rgb; s.alpha *= m.albedo.a;
        s.height = m.nh.w;
        s.ao = mix(1.0, m.orm.x, U.surf.w); s.rough = sat(s.rough * m.orm.y); s.metal = sat(s.metal * m.orm.z);
        if (flags & 8u) != 0u { s.emissive *= m.emissive.rgb; }
    }
    s.ao *= c.ao;
    let time = c.time;
    let uv = c.uv;
    {
        //@USER_SURFACE
        //@SURFACE
    }
    s.rough = clamp(s.rough, 0.03, 1.0);
    return s;
}

fn make_ctx(in: VertexOutput, is_front: bool) -> Ctx {
    var c: Ctx;
    g_slot = mesh[in.instance_index].material_and_lightmap_bind_group_slot & 0xffffu;
    c.tag = mesh[in.instance_index].tag;
    c.time = load_time();
    g_time = c.time;
    c.wpos = in.world_position.xyz;
    let d = view.world_position - c.wpos;
    c.dist = length(d);
    c.view = pbr_functions::calculate_view(in.world_position, view.clip_from_view[3].w == 1.0);
    c.front = pbr_functions::winding_corrected_front_facing(mesh[in.instance_index].flags, is_front);
    var n = vec3<f32>(0.0, 1.0, 0.0);
@if(!PREPASS_PIPELINE)
    n = in.world_normal;
@if(PREPASS_PIPELINE && NORMAL_PREPASS_OR_DEFERRED_PREPASS)
    n = in.world_normal;
    n = normalize(n);
    if !c.front { n = -n; }
    c.wnormal = n;
    c.pos = c.wpos; c.nrm = n;
    g_frame = mat3x3<f32>(1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0);
    if params().flags.z != 0u {
        let w = mesh_functions::get_world_from_local(in.instance_index);
        g_frame = mat3x3<f32>(normalize(w[0].xyz), normalize(w[1].xyz), normalize(w[2].xyz));
        c.pos = (c.wpos - w[3].xyz) * g_frame; c.nrm = n * g_frame;
    }
@if(VERTEX_UVS_A)
    c.uv = in.uv;
    c.ao = 1.0; c.edge = 0.5;
@if(VERTEX_UVS_B)
    c.ao = in.uv_b.x;
@if(VERTEX_UVS_B)
    c.edge = in.uv_b.y;
    c.color = vec4<f32>(1.0);
@if(VERTEX_COLORS)
    c.color = in.color;
    c.frag = in.position;
    return c;
}

@if(!PREPASS_PIPELINE && IRRADIANCE_VOLUME) {
// Light from the live grids (src/live.rs): 32 x 16 x 32 points, a fine and a coarse grid one after the
// other in one picture, then a layer with their place and the sky's own light. Points inside solid
// things have an alpha of 0 and so take no part when neighbours are blended.
const GRID = vec3<f32>(32.0, 16.0, 32.0);
fn gi_read(uvw: vec3<f32>) -> vec4<f32> {
@if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
    return textureSampleLevel(irradiance_volumes[light_probes.irradiance_volumes[0].cubemap_index], irradiance_volume_sampler, uvw, 0.0);
@if(!MULTIPLE_LIGHT_PROBES_IN_ARRAY)
    return textureSampleLevel(irradiance_volume, irradiance_volume_sampler, uvw, 0.0);
}
fn gi_load(p: vec3<u32>) -> vec4<f32> {
@if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
    return textureLoad(irradiance_volumes[light_probes.irradiance_volumes[0].cubemap_index], p, 0);
@if(!MULTIPLE_LIGHT_PROBES_IN_ARRAY)
    return textureLoad(irradiance_volume, p, 0);
}
fn gi_note(i: u32) -> vec4<f32> { return gi_load(vec3<u32>(i, 0u, 256u)); }
/// Where to read a grid for a place given in cells, so that only points with a clear way to it count.
/// `w` is how many do. Most walls follow the axes closely enough to decide this for each axis apart.
fn gi_spot(cell: vec3<f32>, grid: u32) -> vec4<f32> {
    let q = clamp(cell, vec3<f32>(0.5), GRID - 0.5) - 0.5;
    let b = min(floor(q), GRID - 2.0); let f = q - b;
    var one = vec3<f32>(0.0); var all = 0.0;
    for (var k = 0u; k < 8u; k++) {
        let o = vec3<f32>(vec3<u32>(k & 1u, (k >> 1u) & 1u, k >> 2u));
        let far = gi_load(vec3<u32>(b + o) + vec3<u32>(0u, 0u, 192u + 32u * grid));
        if far.w == 0.0 { continue; }
        let d = f - o;
        let up = floor(far.xyz / 32.0); let down = far.xyz - up * 32.0;
        // Beyond one cell nothing can be in between.
        let reach = select(down, up, d > vec3<f32>(0.0)) / 31.0;
        let v = clamp((reach - abs(d)) * 8.0 + 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
        let t = 1.0 - abs(d);
        let w = t.x * t.y * t.z * v.x * v.y * v.z;
        one += o * w; all += w;
    }
    // Out of sight of all of them, take them as they are.
    return vec4<f32>(b + mix(f, one / max(all, 0.0001), sat(all * 12.0)) + 0.5, 1.0);
}
fn gi_cube(p: vec3<f32>, grid: f32, N: vec3<f32>) -> vec3<f32> {
    let neg = select(vec3<f32>(0.0), vec3<f32>(16.0), N < vec3<f32>(0.0));
    let size = vec3<f32>(32.0, 32.0, 257.0);
    let z = grid * 96.0;
    let NN = N * N;
    let v = gi_read((p + vec3<f32>(0.0, neg.x, z)) / size) * NN.x + gi_read((p + vec3<f32>(0.0, neg.y, z + 32.0)) / size) * NN.y + gi_read((p + vec3<f32>(0.0, neg.z, z + 64.0)) / size) * NN.z;
    return v.rgb / max(v.a, 0.001);
}
/// Average light from around a direction: of the sky (`first` 2), or of what the mirror image shows (8).
fn gi_sides(N: vec3<f32>, first: u32) -> vec3<f32> {
    let NN = N * N;
    return gi_note(first + select(1u, 0u, N.x < 0.0)).rgb * NN.x + gi_note(first + select(3u, 2u, N.y < 0.0)).rgb * NN.y + gi_note(first + select(5u, 4u, N.z < 0.0)).rgb * NN.z;
}
/// How far inside a grid a place is: 0 at its edge, 1 from a tenth of its width on.
fn gi_inside(at: vec3<f32>) -> f32 {
    let e = (0.5 - abs(at)) * GRID;
    return sat((min(e.x, min(e.y, e.z)) - 0.5) / 2.0);
}
/// Light arriving from around `N` and from around `R`.
/// `near` is 1 inside the fine grid.
struct Around { soft: vec3<f32>, seen: vec3<f32>, near: f32 };
fn gi_light(P: vec3<f32>, n: vec3<f32>, V: vec3<f32>, N: vec3<f32>, R: vec3<f32>) -> Around {
    let fine = gi_note(0u); let wide = gi_note(1u);
    // The grid's place comes from the probe's matrix, which is exact however far out the world is.
    let c = (vec4<f32>(P, 1.0) * light_probes.irradiance_volumes[0].light_from_world_transposed) * GRID * wide.w;
    let away = n * 0.4 + V * 0.1;
    let a = (c / wide.w + away) / GRID;
    let b = ((c - fine.xyz) / fine.w + away) / GRID;
    var out = Around(gi_sides(N, 2u), gi_sides(R, 2u), 0.0);
    let kb = gi_inside(b);
    out.near = kb;
    if kb < 1.0 {
        let ka = gi_inside(a);
        if ka > 0.0 { let s = gi_spot((a + 0.5) * GRID, 1u); let k = ka; out.soft = mix(out.soft, gi_cube(s.xyz, 1.0, N), k); out.seen = mix(out.seen, gi_cube(s.xyz, 1.0, R), k); }
    }
    if kb > 0.0 { let s = gi_spot((b + 0.5) * GRID, 0u); let k = kb; out.soft = mix(out.soft, gi_cube(s.xyz, 0.0, N), k); out.seen = mix(out.seen, gi_cube(s.xyz, 0.0, R), k); }
    return out;
}
/// How much open sky is straight above a place: 0 under a roof.
fn gi_sky(P: vec3<f32>, n: vec3<f32>) -> f32 {
    if light_probes.irradiance_volume_count == 0 || light_probes.irradiance_volumes[0].intensity >= 0.0 { return 1.0; }
    let fine = gi_note(0u); let wide = gi_note(1u);
    let c = (vec4<f32>(P, 1.0) * light_probes.irradiance_volumes[0].light_from_world_transposed) * GRID * wide.w;
    let a = (c / wide.w + n * 0.5) / GRID;
    let b = ((c - fine.xyz) / fine.w + n * 0.5) / GRID;
    let near = gi_inside(b) > 0.0;
    if !near && gi_inside(a) <= 0.0 { return 1.0; }
    let q = clamp((select(a, b, near) + 0.5) * GRID, vec3<f32>(0.5), GRID - 0.5) - 0.5;
    let k = min(floor(q), GRID - 2.0); let f = q - k;
    var sum = 0.0; var all = 0.0001;
    for (var i = 0u; i < 8u; i++) {
        let o = vec3<f32>(vec3<u32>(i & 1u, (i >> 1u) & 1u, i >> 2u));
        let v = gi_load(vec3<u32>(k + o) + vec3<u32>(0u, 0u, 192u + select(32u, 0u, near))).w;
        if v == 0.0 { continue; }
        let t = 1.0 - abs(f - o); let w = t.x * t.y * t.z;
        sum += (v - 0.25) / 0.75 * w; all += w;
    }
    return smoothstep(0.25, 0.75, sum / all);
}
/// Bounced light for a surface. It takes the place of what the renderer would add for the sky, and
/// dims the sky's reflection where little of the sky can be seen.
fn live_light(pbr: ptr<function, pbr_types::PbrInput>) -> vec3<f32> {
    if light_probes.irradiance_volume_count == 0 || light_probes.irradiance_volumes[0].intensity >= 0.0 { return vec3<f32>(0.0); }
    let m = (*pbr).material;
    let P = (*pbr).world_position.xyz; let n = normalize((*pbr).world_normal); let V = (*pbr).V; let N = (*pbr).N;
    let albedo = m.base_color.rgb * (1.0 - m.metallic) * (1.0 - m.specular_transmission);
    let R = reflect(-V, N);
    let around = gi_light(P, n, V, N, R);
    let soft = around.soft; let seen = around.seen;
    // The mirror image was taken at the camera. Where less light comes from that side than there, dim it.
    let open = sat(luma(seen) / max(luma(mix(gi_sides(R, 2u), gi_sides(R, 8u), around.near)), 0.0001));
    // Karis 2014, "Physically Based Shading on Mobile"
    let f0 = mix(0.16 * m.reflectance * m.reflectance, m.base_color.rgb, m.metallic);
    let nv = max(dot(N, V), 0.0001);
    let r = m.perceptual_roughness * vec4<f32>(-1.0, -0.0275, -0.572, 0.022) + vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let a = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
    let ab = vec2<f32>(-1.04, 1.04) * a + r.zw;
    let shine = seen * (1.0 - open) * (f0 * ab.x + ab.y) * (*pbr).specular_occlusion;
    let light = (soft * albedo * (*pbr).diffuse_occlusion + shine) * -light_probes.irradiance_volumes[0].intensity;
    (*pbr).diffuse_occlusion = vec3<f32>(0.0);
    (*pbr).specular_occlusion *= open;
    return light;
}
}

@if(!PREPASS_PIPELINE && !IRRADIANCE_VOLUME && ULTRA_WEATHER)
fn gi_sky(P: vec3<f32>, n: vec3<f32>) -> f32 { return 1.0; }

@if(!PREPASS_PIPELINE && ULTRA_WEATHER) {
/// Rings where drops fall into standing water: how the surface leans.
fn drops(p: vec2<f32>, t: f32, rain: f32) -> vec2<f32> {
    var lean = vec2<f32>(0.0);
    for (var i = 0; i < 2; i++) {
        let q = p * (3.1 + f32(i) * 1.3) + f32(i) * 17.3; let cell = floor(q);
        let h = hash22(cell + f32(i) * 71.0); let age = t * 1.4 + h.x; let life = fract(age);
        let again = hash22(cell + floor(age) * 13.0);
        if again.x > rain { continue; }
        let d = q - cell - 0.5 - (again.yx - 0.5) * 0.4; let l = length(d); let r = life * 0.42;
        lean += d / max(l, 0.001) * sin((l - r) * 60.0) * smoothstep(0.1, 0.0, abs(l - r)) * (1.0 - life) * (1.0 - life);
    }
    return lean;
}
/// Rain makes surfaces dark and shiny and stands in the low places of level ground; snow lies on what faces up.
fn weather(s: ptr<function, Surf>, c: Ctx) {
    let code = lights.ambient_color.w;
    if code < 1.0 || (params().flags.y & 2u) != 0u { return; }
    let sky = gi_sky(c.wpos, c.wnormal);
    let wet = floor(code / 65536.0) / 255.0 * sky; let snow = floor((code % 65536.0) / 256.0) / 255.0 * sky; let rain = (code % 256.0) / 255.0 * sky;
    let up = c.wnormal.y; let at = c.wpos.xz;
    if wet > 0.0 {
        let w = wet * sat(up * 0.7 + 0.65);
        // Only what soaks up water gets darker; metal and polish just shine.
        let soak = w * (1.0 - (*s).metal) * smoothstep(0.15, 0.6, (*s).rough);
        (*s).albedo = mix((*s).albedo, (*s).albedo * (0.45 + 0.25 * (*s).albedo), soak * 0.85);
        (*s).rough = mix((*s).rough, (*s).rough * 0.42 + 0.04, w);
        let low = noise2u(at * 0.31) * 0.62 + noise2u(at * 1.27 + 9.0) * 0.26 + (*s).height * 0.3;
        let pool = smoothstep(0.0, 0.07, wet * 0.72 - 0.12 - low + 0.12 * wet) * smoothstep(0.955, 0.99, up);
        if pool > 0.0 {
            var lean = vec2<f32>(noise2(at * 2.1 + c.time * 0.7), noise2(at * 2.3 - c.time * 0.6)) * 0.006;
            if rain > 0.0 && c.dist < 28.0 { lean += drops(at, c.time, rain) * 0.16 * sat(2.0 - c.dist / 14.0); }
            (*s).albedo *= mix(1.0, mix(0.55, 0.9, (*s).metal), pool); (*s).rough = mix((*s).rough, 0.035, pool);
            (*s).normal = normalize(mix((*s).normal, normalize(vec3<f32>(lean.x, 1.0, lean.y)), pool));
            (*s).reflectance = mix((*s).reflectance, 0.5, pool); (*s).ao = mix((*s).ao, 1.0, pool);
        }
    }
    if snow > 0.0 {
        // It starts in patches and the hollows, then covers all that is not too steep.
        let patches = noise2u(at * 0.6) * 0.5 + noise2u(at * 3.7) * 0.2 + (*s).height * 0.3;
        let hold = mix(1.05, 0.25, snow) + patches * 0.55 * (1.0 - snow * 0.75);
        let k = smoothstep(hold - 0.12, hold + 0.1, mix(up, (*s).normal.y, 0.45)) * sat(snow * 6.0);
        let q = at * 9.0; let e = 0.35;
        let bump = vec2<f32>(noise2(q + vec2<f32>(e, 0.0)) - noise2(q - vec2<f32>(e, 0.0)), noise2(q + vec2<f32>(0.0, e)) - noise2(q - vec2<f32>(0.0, e))) * 0.14 * sat(1.5 - c.dist / 30.0);
        let glint = step(0.9985, hash21(floor(at * 260.0))) * sat(1.0 - c.dist / 9.0);
        (*s).albedo = mix((*s).albedo, vec3<f32>(0.82, 0.86, 0.92), k); (*s).rough = mix((*s).rough, mix(0.72, 0.15, glint), k); (*s).metal *= 1.0 - k;
        (*s).normal = normalize(mix((*s).normal, normalize(c.wnormal - vec3<f32>(bump.x, 0.0, bump.y)), k)); (*s).ao = mix((*s).ao, 1.0, k * 0.7);
        (*s).emissive *= 1.0 - k * 0.85;
    }
}
}

fn alpha_test(alpha: f32) {
@if(MAY_DISCARD)
    if alpha < 0.5 { discard; }
}

@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    var out: FragmentOutput;
    let c = make_ctx(in, is_front);
    let s = eval_surface(c);
    alpha_test(s.alpha);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
@if(NORMAL_PREPASS)
    out.normal = vec4<f32>(s.normal * 0.5 + 0.5, 1.0);
@if(MOTION_VECTOR_PREPASS)
    out.motion_vector = calculate_motion_vector(in.world_position, in.previous_world_position);
    return out;
}

@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
@if(MAY_DISCARD) {
    let s = eval_surface(make_ctx(in, is_front));
    alpha_test(s.alpha);
}
}

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    let c = make_ctx(in, is_front);
    var s = eval_surface(c);
    alpha_test(s.alpha);
@if(ULTRA_WEATHER)
    weather(&s, c);
    let P = params();
    var pbr = pbr_types::pbr_input_new();
    pbr.flags = mesh[in.instance_index].flags;
    pbr.is_orthographic = view.clip_from_view[3].w == 1.0;
    pbr.V = c.view;
    pbr.frag_coord = in.position;
    pbr.world_position = in.world_position;
    pbr.material.flags = P.flags.w;
    pbr.material.ior = P.more.x;
    pbr.material.attenuation_color = vec4<f32>(P.absorb.rgb, 1.0);
    pbr.material.attenuation_distance = P.absorb.w;
    pbr.material.base_color = vec4<f32>(s.albedo, s.alpha);
    pbr.material.perceptual_roughness = s.rough;
    pbr.material.metallic = s.metal;
    pbr.material.reflectance = vec3<f32>(s.reflectance);
    // Script units to nits: 1 reaches display white at the default exposure.
    s.emissive *= WHITE_NITS;
    pbr.material.emissive = vec4<f32>(s.emissive, 1.0);
    pbr.material.clearcoat = s.clearcoat;
    pbr.material.clearcoat_perceptual_roughness = s.clearcoatRough;
    pbr.material.specular_transmission = s.transmission;
    pbr.material.diffuse_transmission = s.subsurface;
    pbr.material.thickness = s.thickness;
    pbr.N = s.normal;
    pbr.clearcoat_N = c.wnormal;
    pbr.world_normal = c.wnormal;
    pbr.diffuse_occlusion = vec3<f32>(s.ao);
    pbr.specular_occlusion = sat(s.ao * 1.2);
@if(SCREEN_SPACE_AMBIENT_OCCLUSION) {
    let ssao = textureLoad(screen_space_ambient_occlusion_texture, vec2<i32>(in.position.xy - view.viewport.xy), 0).r;
    pbr.diffuse_occlusion = min(pbr.diffuse_occlusion, ssao_multibounce(ssao, s.albedo));
    // Lagarde and de Rousiers 2014, "Moving Frostbite to Physically Based Rendering"
    let r2 = s.rough * s.rough;
    let nv = max(dot(s.normal, c.view), 0.0001);
    pbr.specular_occlusion = min(pbr.specular_occlusion, sat(pow(nv + ssao, exp2(-16.0 * r2 - 1.0)) - 1.0 + ssao));
}
@if(STANDARD_MATERIAL_ANISOTROPY) {
    // Highlights stretch along the texture, or around the shape where there are no coordinates.
    let tb = cotangent(c.wnormal, c.wpos, c.uv);
    let flat_uv = dot(tb[0], tb[0]) < 0.25;
    let t0 = select(tb[0], cross(c.wnormal, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(c.wnormal.y) > 0.99)), flat_uv);
    let t1 = select(tb[1], cross(c.wnormal, t0), flat_uv);
    let T = normalize(t0 * P.more.z + t1 * P.more.w);
    pbr.anisotropy_strength = P.more.y;
    pbr.anisotropy_T = T;
    pbr.anisotropy_B = normalize(cross(s.normal, T));
}
    apply_decals(&pbr);
    var color: vec4<f32>;
    if s.unlit { color = vec4<f32>(pbr.material.base_color.rgb + s.emissive * view.exposure, s.alpha); } else {
        var more = vec3<f32>(0.0);
@if(IRRADIANCE_VOLUME)
        more = live_light(&pbr);
        color = apply_pbr_lighting(pbr);
        color = vec4<f32>(color.rgb + more * view.exposure + s.through, color.a);
    }
    {
        let U = params();
        let time = c.time;
        {
            //@USER_LIGHT
            //@LIGHT
        }
    }
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, color);
    return out;
}
