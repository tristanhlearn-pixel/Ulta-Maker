import bevy_pbr::render::{
    mesh_functions,
    mesh_bindings::mesh,
    mesh_view_bindings::{view, globals},
    view_transformations::{position_world_to_clip, depth_ndc_to_view_z},
    pbr_types, pbr_functions,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};
@if(DEPTH_PREPASS)
import bevy_pbr::prepass::utils::prepass_depth;

struct Particle { pos: vec3<f32>, age: f32, vel: vec3<f32>, life: f32, color: vec4<f32>, size: f32, rot: f32, spin: f32, seed: f32, custom: vec4<f32> };
struct Look { mode: vec4<u32>, a: vec4<f32>, sheet: vec4<f32>, curve: array<vec4<f32>, 32>, sizes: array<vec4<f32>, 8>, user: array<vec4<f32>, 16> };
@group(constants::MATERIAL_BIND_GROUP) @binding(50) var<uniform> L: Look;
@group(constants::MATERIAL_BIND_GROUP) @binding(51) var<storage, read> P: array<Particle>;
@group(constants::MATERIAL_BIND_GROUP) @binding(52) var fx_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(53) var fx_samp: sampler;

//@NOISE
//@FUNCTIONS

struct Vin { @builtin(instance_index) inst: u32, @location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) uv_b: vec2<f32> };
struct Vout {
    @builtin(position) position: vec4<f32>,
    @location(0) wpos: vec4<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) color: vec4<f32>,
    @location(4) @interpolate(flat) data: vec4<f32>, @location(5) @interpolate(flat) inst: u32, @location(6) @interpolate(flat) custom: vec4<f32>,
};

fn curve(t: f32) -> vec4<f32> { let x = sat(t) * 31.0; let i = u32(min(x, 30.0)); return mix(L.curve[i], L.curve[i + 1u], x - f32(i)); }
fn size_at(t: f32) -> f32 { let x = sat(t) * 31.0; let i = u32(min(x, 30.0)); let a = L.sizes[i / 4u][i % 4u]; let j = i + 1u; return mix(a, L.sizes[j / 4u][j % 4u], x - f32(i)); }

@vertex
fn vertex(v: Vin) -> Vout {
    var o: Vout;
    let p = P[u32(v.uv_b.x + 0.5)];
    let t = p.age / max(p.life, 0.0001);
    o.inst = v.inst;
    if p.life <= 0.0 || p.age >= p.life { o.position = vec4<f32>(0.0, 0.0, 0.0, 1.0); return o; }
    let world = mesh_functions::get_world_from_local(v.inst);
    var center = p.pos; var vel = p.vel; var scale = 1.0;
    if (L.mode.x & 1u) != 0u { center = (world * vec4<f32>(p.pos, 1.0)).xyz; vel = (world * vec4<f32>(p.vel, 0.0)).xyz; scale = length(world[1].xyz); }
    let size = p.size * size_at(t) * scale;
    let to = normalize(view.world_position - center);
    let s = sin(p.rot); let c = cos(p.rot);
    var pos: vec3<f32>; var n = to;
    if L.mode.y == 9u {
        // Solid mesh, tumbling about an axis of its own.
        let ax = normalize(hash33(vec3<f32>(p.seed * 991.0, p.seed * 317.0, 3.0)) - 0.5);
        let q = v.position * size;
        pos = center + q * c + cross(ax, q) * s + ax * dot(ax, q) * (1.0 - c);
        n = normalize(v.normal * c + cross(ax, v.normal) * s + ax * dot(ax, v.normal) * (1.0 - c));
    } else {
        var r = view.world_from_view[0].xyz; var u = view.world_from_view[1].xyz;
        let sp = length(vel);
        if L.mode.y == 1u && sp > 0.001 { u = vel / sp; r = normalize(cross(u, to)); }
        if L.mode.y == 2u { u = vec3<f32>(0.0, 1.0, 0.0); r = normalize(cross(u, to)); }
        if L.mode.y == 3u { r = vec3<f32>(1.0, 0.0, 0.0); u = vec3<f32>(0.0, 0.0, -1.0); n = vec3<f32>(0.0, 1.0, 0.0); }
        var q = v.position.xy;
        if L.mode.y != 1u { q = vec2<f32>(q.x * c - q.y * s, q.x * s + q.y * c); } else { q.y *= 1.0 + L.a.x * sp / max(size, 0.001); }
        pos = center + (r * q.x + u * q.y) * size;
    }
    o.wpos = vec4<f32>(pos, 1.0);
    o.position = position_world_to_clip(pos);
    o.normal = n;
    o.uv = v.uv;
    if L.sheet.x > 1.0 || L.sheet.y > 1.0 {
        let f = floor(fract(t * L.sheet.z + p.seed * L.sheet.w) * L.sheet.x * L.sheet.y);
        o.uv = (v.uv + vec2<f32>(f % L.sheet.x, floor(f / L.sheet.x))) / L.sheet.xy;
    }
    o.color = p.color * curve(t);
    o.data = vec4<f32>(t, p.seed, size, p.age);
    o.custom = p.custom;
    return o;
}

/// Built-in sprite shapes; q is -1..1 across the particle.
fn sprite(kind: u32, q: vec2<f32>, t: f32, seed: f32, time: f32) -> f32 {
    let r = length(q);
    switch kind {
        case 1u: { return smoothstep(1.0, 0.9, r); }
        case 2u: { return smoothstep(0.16, 0.0, abs(r - 0.82)); }
        case 3u: { let a = max(0.0, 1.0 - abs(q.x) * 1.4); return pow(a, 6.0) * smoothstep(1.0, 0.3, abs(q.y)); }
        case 4u: { let n = fbm2(q * 1.3 + seed * 57.0 + vec2<f32>(0.0, -t * 0.6), 5) * 0.9 + 0.5; return smoothstep(1.0, 0.15, r + (0.5 - n) * 0.75) * sat(n * 1.4); }
        case 5u: { let w = q.x * (1.3 + q.y * 0.6); let n = fbm2(vec2<f32>(q.x * 1.6, q.y * 1.1 - time * 2.2) + seed * 37.0, 4); return smoothstep(0.75, 0.1, length(vec2<f32>(w, q.y * 0.9 + 0.1)) - n * 0.55); }
        case 6u: { let a = atan2(q.y, q.x); let k = pow(abs(cos(a * 2.0)), 40.0); return sat(exp(-r * 5.0) + k * pow(sat(1.0 - r), 2.0)); }
        case 7u: { return 1.0; }
        default: { let k = sat(1.0 - r); return k * k * (3.0 - 2.0 * k); }
    }
}

@fragment
fn fragment(in: Vout) -> @location(0) vec4<f32> {
    let t = in.data.x; let seed = in.data.y; let time = globals.time; let uv = in.uv; let q = in.uv * 2.0 - 1.0; let custom = in.custom;
    var color = in.color;
    var emissive = vec3<f32>(0.0);
    var normal = normalize(in.normal);
    if L.mode.y != 9u { color.a *= sprite(L.mode.z, q, t, seed, time); }
    if (L.mode.x & 2u) != 0u { color *= textureSampleBias(fx_tex, fx_samp, uv, view.mip_bias); }
@if(DEPTH_PREPASS) {
    if L.a.y > 0.0 {
        let scene = depth_ndc_to_view_z(max(prepass_depth(in.position, 0u), 1e-7));
        let here = depth_ndc_to_view_z(in.position.z);
        color.a *= sat((here - scene) / L.a.y);
    }
}
    // Fade before the camera passes through a sprite.
    if L.mode.y != 9u { color.a *= smoothstep(0.1, 0.6, distance(view.world_position, in.wpos.xyz)); }
//@UNIFORMS
    {
//@LOOK
    }
    if color.a < 0.002 { discard; }
    var pbr = pbr_types::pbr_input_new();
    pbr.material.flags = L.mode.w;
    pbr.material.base_color = color;
    pbr.frag_coord = in.position; pbr.world_position = in.wpos;
    pbr.V = pbr_functions::calculate_view(in.wpos, view.clip_from_view[3].w == 1.0);
    pbr.flags = mesh[in.inst].flags;
    var out = vec4<f32>(color.rgb * L.a.z, color.a);
    if (L.mode.x & 4u) != 0u {
        // Rounded normal: smoke reads as volume instead of a flat card.
        var n = normal;
        if L.mode.y != 9u { let e = clamp(q, vec2<f32>(-0.95), vec2<f32>(0.95)); n = normalize(view.world_from_view[0].xyz * e.x - view.world_from_view[1].xyz * e.y + normal * sqrt(max(1.0 - dot(e, e), 0.05))); }
        pbr.N = n; pbr.world_normal = n; pbr.clearcoat_N = n;
        pbr.material.perceptual_roughness = 1.0; pbr.material.metallic = L.a.w; pbr.material.reflectance = vec3<f32>(0.2);
        pbr.material.diffuse_transmission = select(0.35, 0.0, L.mode.y == 9u);
        out = apply_pbr_lighting(pbr);
        out = vec4<f32>(out.rgb + color.rgb * (L.a.z - 1.0), color.a);
    }
    out = vec4<f32>(out.rgb + emissive, out.a);
    return main_pass_post_lighting_processing(pbr, out);
}
