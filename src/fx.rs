//! GPU particle systems. Spawning, motion and looks are WGSL, so a game can write any behaviour; the
//! common cases are plain options.
use crate::env::MainCamera;
use crate::script::{Owned, opts::*};
use crate::tex::{NOISE, swizzle};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::core_pipeline::{prepass::ViewPrepassTextures, schedule::{Core3d, Core3dSystems}};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{storage_buffer_sized, texture_depth_2d, uniform_buffer_sized};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::storage::{GpuShaderBuffer, ShaderBuffer};
use bevy::render::view::ExtractedView;
use bevy::render::{Extract, ExtractSchedule, RenderApp};
use bevy::shader::ShaderRef;
use mlua::prelude::*;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, RwLock};

const STRIDE: u64 = 80;

#[derive(Clone, Copy, Debug, ShaderType)]
pub struct Look {
    mode: UVec4,
    a: Vec4,
    sheet: Vec4,
    curve: [Vec4; 32],
    sizes: [Vec4; 8],
    user: [Vec4; 16],
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
#[bind_group_data(FxKey)]
pub struct FxMat {
    #[uniform(50)]
    look: Look,
    #[storage(51, read_only)]
    particles: Handle<ShaderBuffer>,
    #[texture(52)]
    #[sampler(53)]
    tex: Option<Handle<Image>>,
    alpha: AlphaMode,
    shader: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct FxKey(u64);
impl From<&FxMat> for FxKey {
    fn from(m: &FxMat) -> Self {
        FxKey(m.shader)
    }
}

static POOL: LazyLock<RwLock<HashMap<u64, Handle<Shader>>>> = LazyLock::new(Default::default);

impl Material for FxMat {
    fn vertex_shader() -> ShaderRef {
        crate::mat::PLACEHOLDER.into()
    }
    fn fragment_shader() -> ShaderRef {
        crate::mat::PLACEHOLDER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        self.alpha
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(_: &MaterialPipeline, d: &mut RenderPipelineDescriptor, layout: &MeshVertexBufferLayoutRef, key: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(s) = POOL.read().unwrap_or_else(|e| e.into_inner()).get(&key.bind_group_data.0) {
            d.vertex.shader = s.clone();
            if let Some(f) = &mut d.fragment {
                f.shader = s.clone();
            }
        }
        d.vertex.buffers = vec![layout.0.get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0), Mesh::ATTRIBUTE_NORMAL.at_shader_location(1), Mesh::ATTRIBUTE_UV_0.at_shader_location(2), Mesh::ATTRIBUTE_UV_1.at_shader_location(3)])?];
        d.primitive.cull_mode = None;
        Ok(())
    }
}

/// One particle layer, parsed and compiled.
#[derive(Clone)]
pub struct Def {
    pub name: String,
    max: u32,
    rate: f32,
    /// `(time, count)`.
    bursts: Vec<(f32, u32)>,
    duration: f32,
    looped: bool,
    delay: f32,
    life: Vec2,
    speed: Vec2,
    size: Vec2,
    spin: Vec2,
    spread: f32,
    shape: u32,
    shape_a: Vec4,
    drag: f32,
    bounce: f32,
    inherit: f32,
    gravity: Vec3,
    turb: Vec3,
    attract: Option<(Vec3, f32)>,
    flags: u32,
    user: [Vec4; 16],
    users: Vec<String>,
    sim: Handle<Shader>,
    look: Look,
    alpha: AlphaMode,
    draw: u64,
    tex: Option<Handle<Image>>,
    mesh: Handle<Mesh>,
}

#[derive(Component)]
pub struct Emitter {
    def: Arc<Def>,
    buffer: Handle<ShaderBuffer>,
    clock: f32,
    owed: f32,
    total: u32,
    last_birth: f32,
    pub rate: f32,
    pub stopped: bool,
    pub user: [Vec4; 16],
    pub attract: Option<Vec3>,
    seed: u32,
    prev: Vec3,
    vel: Vec3,
}

fn ramp(keys: &[(f32, Vec4)], n: usize) -> Vec<Vec4> {
    (0..n)
        .map(|i| {
            let t = i as f32 / (n - 1) as f32;
            let k = keys.partition_point(|k| k.0 <= t);
            if k == 0 { keys[0].1 } else if k == keys.len() { keys[k - 1].1 } else { let (a, b) = (keys[k - 1], keys[k]); a.1.lerp(b.1, (t - a.0) / (b.0 - a.0).max(1e-5)) }
        })
        .collect()
}

/// `0.5`, `{0, 1, 0}` (evenly spaced) or `{{0, 0}, {0.2, 1}, {1, 0}}` (time, value).
fn keys(v: Option<LuaValue>, d: f32, what: &str) -> LuaResult<Vec<(f32, Vec4)>> {
    let num = |v: &LuaValue| v.as_number().or(v.as_integer().map(|i| i as f64)).map(|n| n as f32);
    match v {
        None => Ok(vec![(0.0, Vec4::splat(d))]),
        Some(LuaValue::Table(t)) => {
            let l: Vec<LuaValue> = t.sequence_values().collect::<LuaResult<_>>()?;
            let n = (l.len().max(2) - 1) as f32;
            l.iter().enumerate().map(|(i, x)| match (num(x), x) {
                (Some(x), _) => Ok((i as f32 / n, Vec4::splat(x))),
                (_, LuaValue::Table(k)) => Ok((k.get(1)?, Vec4::splat(k.get(2)?))),
                _ => err(format!("{what}: use a number, {{a, b, c}} or {{{{time, value}}, ...}}")),
            }).collect()
        }
        Some(x) => num(&x).map(|n| vec![(0.0, Vec4::splat(n))]).ok_or_else(|| LuaError::runtime(format!("{what}: use a number, {{a, b, c}} or {{{{time, value}}, ...}}"))),
    }
}

fn colors(v: Option<LuaValue>, lua: &Lua, what: &str) -> LuaResult<Vec<(f32, Vec4)>> {
    match &v {
        None => Ok(vec![(0.0, Vec4::ONE)]),
        Some(LuaValue::Table(t)) if matches!(t.get::<LuaValue>(1)?, LuaValue::Table(_) | LuaValue::String(_) | LuaValue::Vector(_)) => {
            let l: Vec<LuaValue> = t.sequence_values().collect::<LuaResult<_>>()?;
            let n = (l.len().max(2) - 1) as f32;
            l.into_iter().enumerate().map(|(i, x)| {
                if let LuaValue::Table(k) = &x && let Ok(time) = k.get::<f32>(1) && !matches!(k.get::<LuaValue>(2)?, LuaValue::Number(_) | LuaValue::Integer(_)) {
                    return Ok((time, k.get::<Col>(2)?.0));
                }
                Ok((i as f32 / n, Col::from_lua(x, lua)?.0))
            }).collect::<LuaResult<Vec<_>>>().map_err(|e| LuaError::runtime(format!("{what}: {}", plain(&e))))
        }
        Some(x) => Ok(vec![(0.0, Col::from_lua(x.clone(), lua)?.0)]),
    }
}

fn pair(v: Option<LuaValue>, d: Vec2, what: &str) -> LuaResult<Vec2> {
    match v {
        None => Ok(d),
        Some(LuaValue::Table(t)) => Ok(vec2(t.get(1)?, t.get::<Option<f32>>(2)?.unwrap_or(t.get(1)?))),
        Some(x) => x.as_number().or(x.as_integer().map(|i| i as f64)).map(|n| Vec2::splat(n as f32)).ok_or_else(|| LuaError::runtime(format!("{what}: use a number or a {{min, max}} range"))),
    }
}

fn particle_mesh(max: u32, solid: Option<&ugeo::Geo>) -> Mesh {
    let (pos, nrm, uv, idx): (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) = match solid {
        Some(g) => (g.pos.iter().map(|p| p.to_array()).collect(), g.nrm.iter().map(|p| p.to_array()).collect(), g.uv.iter().map(|p| p.to_array()).collect(), g.idx.clone()),
        None => (vec![[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]], vec![[0.0, 0.0, 1.0]; 4], vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], vec![0, 1, 2, 0, 2, 3]),
    };
    let n = pos.len() as u32;
    let rep = |v: &Vec<[f32; 3]>| (0..max).flat_map(|_| v.iter().copied()).collect::<Vec<_>>();
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::RENDER_WORLD);
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, rep(&pos));
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, rep(&nrm));
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, (0..max).flat_map(|_| uv.iter().copied()).collect::<Vec<_>>());
    m.insert_attribute(Mesh::ATTRIBUTE_UV_1, (0..max).flat_map(|i| std::iter::repeat_n([i as f32, 0.0], n as usize)).collect::<Vec<_>>());
    m.insert_indices(Indices::U32((0..max).flat_map(|i| idx.iter().map(move |k| k + i * n)).collect()));
    m
}

/// Quad meshes are shared by every effect of similar size.
#[derive(Resource, Default)]
pub struct Cache {
    quads: HashMap<u32, Handle<Mesh>>,
    pub defs: HashMap<String, Vec<Arc<Def>>>,
}

pub fn parse(w: &mut World, lua: &Lua, what: &str, t: LuaTable) -> LuaResult<Arc<Def>> {
    let o = Opts::new(Some(t), what);
    let life = pair(o.get("life")?, vec2(1.0, 1.0), what)?;
    let rate = o.f("rate", 0.0)?;
    let duration = o.f("duration", 1.0)?;
    let looped = o.flag("loop", rate > 0.0 && o.table().is_some_and(|t| !t.contains_key("duration").unwrap_or(false)))?;
    let mut bursts: Vec<(f32, u32)> = Vec::new();
    match o.get::<LuaValue>("burst")? {
        None => {}
        Some(LuaValue::Table(l)) => for b in l.sequence_values::<LuaTable>() { let b = b?; bursts.push((b.get(1)?, b.get(2)?)); },
        Some(v) => bursts.push((0.0, v.as_number().or(v.as_integer().map(|i| i as f64)).ok_or_else(|| LuaError::runtime(format!("{what}: burst is a count or {{{{time, count}}, ...}}")))? as u32)),
    }
    if rate <= 0.0 && bursts.is_empty() {
        return err(format!("{what}: give a `rate` (particles per second) or a `burst` (count)"));
    }
    let need = (rate * life.y + bursts.iter().map(|b| b.1).sum::<u32>() as f32 * if looped { (life.y / duration).ceil().max(1.0) } else { 1.0 }) * 1.1 + 8.0;
    let max = o.u("max", need as u32)?.clamp(1, 1_000_000);
    let (mut shape, mut a) = (0, Vec4::ZERO);
    let mut spread = o.f("spread", 0.0)?;
    if let Some(s) = o.get::<LuaTable>("shape")? {
        let so = Opts::new(Some(s), format!("{what} shape"));
        let r = so.f("radius", 0.5)?;
        match so.s("type")?.as_deref().unwrap_or("point") {
            "point" => {}
            "sphere" => { shape = 1; a = vec4(r, 0.0, 0.0, so.flag("surface", false)? as u8 as f32); }
            "box" => { shape = 2; a = so.v3("size", Vec3::ONE)?.extend(0.0); }
            "ring" => { shape = 3; a = vec4(r, so.f("thickness", 0.0)?, 0.0, 0.0); }
            "disc" => { shape = 4; a = vec4(r, 0.0, 0.0, 0.0); }
            "line" => { shape = 5; a = vec4(so.f("length", 1.0)?, 0.0, 0.0, 0.0); }
            "cone" => { shape = 4; a = vec4(so.f("radius", 0.05)?, 0.0, 0.0, 0.0); if spread == 0.0 { spread = 20.0; } }
            k => return err(unknown(&format!("{what} shape type"), k, ["point", "sphere", "box", "ring", "disc", "line", "cone"].into_iter())),
        }
        so.allow(&["surface", "size", "thickness", "length", "radius"]);
        so.finish()?;
    }
    let g = match o.get::<LuaValue>("gravity")? { None => Vec3::ZERO, Some(v) => match v.as_number().or(v.as_integer().map(|i| i as f64)) { Some(n) => vec3(0.0, -n as f32, 0.0), None => V3::from_lua(v, lua)?.0 } };
    let turb = match o.get::<LuaValue>("turbulence")? { None => Vec3::ZERO, Some(LuaValue::Table(t)) => { let t = Opts::new(Some(t), format!("{what} turbulence")); let v = vec3(t.f("strength", 1.0)?, 1.0 / t.f("scale", 1.0)?.max(1e-3), t.f("speed", 0.3)?); t.finish()?; v } Some(v) => vec3(v.as_number().or(v.as_integer().map(|i| i as f64)).unwrap_or(0.0) as f32, 1.0, 0.3) };
    let attract = o.get::<LuaTable>("attract")?.map(|t| -> LuaResult<_> { let t = Opts::new(Some(t), format!("{what} attract")); let v = (t.v3("to", Vec3::ZERO)?, t.f("strength", 5.0)?); t.finish()?; Ok(v) }).transpose()?;
    let local = match o.s("space")?.as_deref() { None | Some("world") => false, Some("local") => true, Some(k) => return err(unknown(&format!("{what} space"), k, ["world", "local"].into_iter())) };
    let collide = o.flag("collide", false)?;
    let random_rot = o.flag("randomRotation", true)?;
    let users = uniforms(o.get("uniforms")?, what, 16)?;
    let mut user = [Vec4::ZERO; 16];
    users.iter().enumerate().for_each(|(i, u)| user[i] = u.1);
    let decl = |base: &str| -> String { users.iter().enumerate().map(|(i, u)| format!("    let {} = {base}.user[{i}]{};\n", u.0, swizzle(u.2))).collect() };
    let functions = crate::gpu::own("functions", &o.text("functions")?);
    let shelter = o.flag("shelter", false)?;
    let (roof, roof_at) = if shelter { ("    roof_from: vec4<f32>, roof: array<vec4<f32>, 256>,", "/// Height of the highest thing at a place, or far below where nothing is known.\nfn roof_at(p: vec3<f32>) -> f32 { let q = vec2<i32>(floor(p.xz - E.roof_from.xy)); if any(q < vec2<i32>(0)) || any(q > vec2<i32>(31)) { return -1e9; } let i = q.y * 32 + q.x; return E.roof[i / 4][i % 4]; }") } else { ("", "fn roof_at(p: vec3<f32>) -> f32 { return -1e9; }") };
    let sim_src = include_str!("shaders/fx_sim.wgsl").replace("//@ROOF_AT", roof_at).replace("//@ROOF", roof).replace("//@NOISE", NOISE).replace("//@FUNCTIONS", &functions).replace("//@UNIFORMS", &decl("E")).replace("//@INIT", &crate::gpu::own("init", &o.text("init")?)).replace("//@UPDATE", &crate::gpu::own("update", &o.text("update")?));
    crate::gpu::validate(&sim_src).map_err(|e| LuaError::runtime(format!("{what}: shader error in {e}")))?;
    let draw_src = include_str!("shaders/fx_draw.wesl").replace("//@NOISE", NOISE).replace("//@FUNCTIONS", &functions).replace("//@UNIFORMS", &decl("L")).replace("//@LOOK", &o.text("look")?);
    let look_code = o.text("look")?;
    if !look_code.trim().is_empty() && !look_code.contains("::") {
        crate::gpu::validate(&format!("{NOISE}\nstruct Look {{ user: array<vec4<f32>, 16> }};\nvar<private> L: Look;\n{functions}\nfn look(t: f32, seed: f32, time: f32, uv: vec2<f32>, q: vec2<f32>, custom: vec4<f32>) -> vec4<f32> {{\nvar color = vec4<f32>(1.0); var emissive = vec3<f32>(0.0); var normal = vec3<f32>(0.0, 1.0, 0.0);\n{}{{\n{}}}\nreturn color + vec4<f32>(emissive + normal, 0.0);\n}}\n@fragment fn main() -> @location(0) vec4<f32> {{ return look(0.5, 0.5, 0.5, vec2<f32>(0.5), vec2<f32>(0.5), vec4<f32>(0.5)); }}", decl("L"), crate::gpu::own("look", &look_code))).map_err(|e| LuaError::runtime(format!("{what}: shader error in {e}")))?;
    }

    let solid = match o.get::<LuaValue>("mesh")? {
        None => None,
        Some(LuaValue::UserData(u)) if u.is::<crate::script::geo_api::G>() => Some(u.borrow::<crate::script::geo_api::G>()?.0.clone()),
        Some(LuaValue::String(s)) => Some((*crate::script::assets::model(w, lua, &s.to_string_lossy(), None)?.geo).clone()),
        Some(v) => return err(format!("{what}: `mesh` is a model name or a Geo, got {}", describe(&v))),
    };
    if let Some(g) = &solid && g.pos.len() as u64 * max as u64 > 4_000_000 {
        return err(format!("{what}: {} vertices x {max} particles is too much; simplify the mesh or lower `max`", g.pos.len()));
    }
    let blend = o.s("blend")?;
    let alpha = match blend.as_deref() { None | Some("alpha") => if solid.is_some() { AlphaMode::Opaque } else { AlphaMode::Blend }, Some("add") => AlphaMode::Add, Some("multiply") => AlphaMode::Multiply, Some("premultiplied") => AlphaMode::Premultiplied, Some(k) => return err(unknown(&format!("{what} blend"), k, ["alpha", "add", "multiply", "premultiplied"].into_iter())) };
    let sprite = match o.s("sprite")?.as_deref() { None | Some("soft") => 0, Some("disc") => 1, Some("ring") => 2, Some("spark") => 3, Some("smoke") => 4, Some("flame") => 5, Some("star") => 6, Some("none") => 7, Some(k) => return err(unknown(&format!("{what} sprite"), k, ["soft", "disc", "ring", "spark", "smoke", "flame", "star", "none"].into_iter())) };
    let stretch = o.f("stretch", 0.0)?;
    let orient = match o.s("orient")?.as_deref() { None => if stretch > 0.0 { 1 } else { 0 }, Some("camera") => 0, Some("velocity") => 1, Some("upright") => 2, Some("ground") => 3, Some(k) => return err(unknown(&format!("{what} orient"), k, ["camera", "velocity", "upright", "ground"].into_iter())) };
    let lit = o.flag("lit", solid.is_some() || sprite == 4)?;
    let tex = match o.s("texture")? { Some(t) => crate::script::assets::texture(w, &t)?.albedo, None => None };
    let sheet = match o.get::<LuaTable>("sheet")? { Some(t) => { let s = Opts::new(Some(t), format!("{what} sheet")); let v = vec4(s.f("cols", 1.0)?, s.f("rows", 1.0)?, s.f("cycles", 1.0)?, s.flag("randomStart", false)? as u8 as f32); s.finish()?; v } None => vec4(1.0, 1.0, 1.0, 0.0) };
    let c = ramp(&colors(o.get("color")?, lua, what)?, 32);
    let al = ramp(&keys(o.get("alpha")?, 1.0, what)?, 32);
    let sz = ramp(&keys(o.get("scale")?, 1.0, what)?, 32);
    let mut curve = [Vec4::ONE; 32];
    let mut sizes = [Vec4::ONE; 8];
    for i in 0..32 {
        curve[i] = c[i].truncate().extend(c[i].w * al[i].x);
        sizes[i / 4][i % 4] = sz[i].x;
    }
    // Lighting flags the shared PBR code expects, mirroring the material's blend mode.
    let fog = !matches!(alpha, AlphaMode::Add);
    let flags = (match alpha { AlphaMode::Blend => 2u32, AlphaMode::Premultiplied => 3, AlphaMode::Add => 4, AlphaMode::Multiply => 5, _ => 0 }) << 29 | (fog as u32) << 8;
    let look = Look { mode: uvec4(local as u32 | (tex.is_some() as u32) << 1 | (lit as u32) << 2, if solid.is_some() { 9 } else { orient }, sprite, flags), a: vec4(stretch, if solid.is_some() { 0.0 } else { o.f("soft", 0.4)? }, o.f("glow", 1.0)?, o.f("metal", 0.0)?), sheet, curve, sizes, user };
    let def = Def {
        name: what.into(), max, rate, bursts, duration, looped, delay: o.f("delay", 0.0)?, life, speed: pair(o.get("speed")?, vec2(0.0, 0.0), what)?, size: pair(o.get("size")?, vec2(0.2, 0.2), what)?,
        spin: { let s = pair(o.get("spin")?, Vec2::ZERO, what)?; vec2(s.x.to_radians(), s.y.to_radians()) }, spread: spread.to_radians(), shape, shape_a: a, drag: o.f("drag", 0.0)?, bounce: o.f("bounce", 0.4)?, inherit: o.f("inherit", 0.0)?, gravity: g, turb, attract,
        flags: local as u32 | (collide as u32) << 1 | (random_rot as u32) << 2 | (shelter as u32) << 3, user, users: users.iter().map(|u| u.0.clone()).collect(),
        sim: w.resource_mut::<Assets<Shader>>().add(Shader::from_wgsl(sim_src, format!("ultra/fx_sim_{}.wgsl", crate::gpu::hash(what)))), look, alpha, draw: 0, tex,
        mesh: match &solid { Some(g) => w.resource_mut::<Assets<Mesh>>().add(particle_mesh(max, Some(g))), None => { let n = max.next_power_of_two(); match w.resource::<Cache>().quads.get(&n) { Some(h) => h.clone(), None => { let h = w.resource_mut::<Assets<Mesh>>().add(particle_mesh(n, None)); w.resource_mut::<Cache>().quads.insert(n, h.clone()); h } } } },
    };
    o.allow(&["soft"]);
    o.finish()?;
    let key = crate::gpu::hash(&draw_src);
    if !POOL.read().unwrap_or_else(|e| e.into_inner()).contains_key(&key) {
        let h = w.resource_mut::<Assets<Shader>>().add(Shader::from_wesl(draw_src, format!("ultra/fx_draw_{key:x}.wesl")));
        POOL.write().unwrap_or_else(|e| e.into_inner()).insert(key, h);
    }
    // A power-of-two buffer matches the shared quad mesh, so unused quads read empty particles.
    Ok(Arc::new(Def { draw: key, ..def }))
}

pub fn spawn(w: &mut World, def: &Arc<Def>, tf: Transform, parent: Option<Entity>, seed: u32, user: &[(String, Vec4)]) -> LuaResult<Entity> {
    let n = if def.look.mode.y == 9 { def.max } else { def.max.next_power_of_two() };
    let mut b = ShaderBuffer::new(vec![0u8; (n as u64 * STRIDE) as usize], bevy::asset::RenderAssetUsages::RENDER_WORLD);
    b.buffer_usage |= BufferUsages::STORAGE | BufferUsages::COPY_DST;
    let buffer = w.resource_mut::<Assets<ShaderBuffer>>().add(b);
    let mut u = def.user;
    for (k, v) in user {
        match def.users.iter().position(|n| n == k) { Some(i) => u[i] = *v, None => return err(unknown(&def.name, k, def.users.iter().map(|s| s.as_str()))) }
    }
    let mut look = def.look;
    look.user = u;
    let mat = w.resource_mut::<Assets<FxMat>>().add(FxMat { look, particles: buffer.clone(), tex: def.tex.clone(), alpha: def.alpha, shader: def.draw });
    let at = parent.map_or(Vec3::ZERO, |p| crate::script::world_api::world_tf(w, p).translation.into()) + tf.translation;
    let mut e = w.spawn((Owned, tf, Visibility::default(), Name::new(def.name.clone()), Mesh3d(def.mesh.clone()), MeshMaterial3d(mat), NoFrustumCulling, NotShadowCaster, NotShadowReceiver, Emitter { def: def.clone(), buffer, clock: 0.0, owed: 0.0, total: 0, last_birth: 0.0, rate: 1.0, stopped: false, user: u, attract: None, seed, prev: at, vel: Vec3::ZERO }));
    if let Some(p) = parent {
        e.insert(ChildOf(p));
    }
    Ok(e.id())
}

/// Counts births and retires finished effects.
fn advance(time: Res<Time>, mut q: Query<(Entity, &mut Emitter, &GlobalTransform)>, mut commands: Commands) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (id, mut e, g) in &mut q {
        let d = e.def.clone();
        let t0 = e.clock - d.delay;
        e.clock += dt;
        let t1 = e.clock - d.delay;
        let p = g.translation();
        if e.clock > dt * 1.5 {
            e.vel = (p - e.prev) / dt;
        }
        e.prev = p;
        if t1 <= 0.0 {
            continue;
        }
        let emitting = !e.stopped && (d.looped || t0 < d.duration);
        if emitting {
            let span = if d.looped { dt } else { dt.min(d.duration - t0) };
            e.owed += d.rate * e.rate * span;
            for (at, n) in &d.bursts {
                let hit = if d.looped { let (a, b) = (t0.max(-1e-6).rem_euclid(d.duration), t1.rem_euclid(d.duration)); (a < *at || t0 <= 0.0 && *at == 0.0) && (b >= *at || b < a) || b < a && b >= *at } else { t0 <= *at && t1 > *at };
                if hit { e.owed += *n as f32 * e.rate; }
            }
            let n = e.owed.floor();
            e.owed -= n;
            if n > 0.0 {
                e.total = e.total.wrapping_add((n as u32).min(d.max));
                e.last_birth = e.clock;
            }
        } else if e.clock - e.last_birth > d.life.y + 0.1 {
            commands.entity(id).despawn();
        }
    }
}

#[derive(Clone)]
struct Job {
    entity: Entity,
    def: Arc<Def>,
    buffer: Handle<ShaderBuffer>,
    clock: f32,
    total: u32,
    seed: u32,
    world: Mat4,
    vel: Vec3,
    user: [Vec4; 16],
    attract: Option<Vec3>,
}

#[derive(Resource, Default)]
struct Jobs(Vec<Job>);

/// Heights of whatever is highest around the camera, a metre apart, so rain does not fall through roofs.
#[derive(Resource, Clone, bevy::render::extract_resource::ExtractResource)]
#[extract_app(RenderApp)]
struct Roof {
    at: IVec2,
    high: Vec<f32>,
    next: usize,
}
const UNKNOWN: f32 = 1e9;
const OPEN: f32 = -1e9;

impl Default for Roof {
    fn default() -> Self {
        Roof { at: IVec2::ZERO, high: vec![UNKNOWN; 1024], next: 0 }
    }
}

fn roofs(mut r: ResMut<Roof>, q: Query<&Emitter>, cam: Query<&GlobalTransform, With<MainCamera>>, space: avian3d::prelude::SpatialQuery) {
    if !q.iter().any(|e| e.def.flags & 8 != 0) { return; }
    let Ok(c) = cam.single() else { return };
    let p = c.translation();
    let at = ivec2(p.x.floor() as i32 - 16, p.z.floor() as i32 - 16);
    if at != r.at {
        let (old, d) = (r.high.clone(), at - r.at);
        for i in 0..1024 { let q = ivec2(i % 32, i / 32) + d; r.high[i as usize] = if q.cmpge(IVec2::ZERO).all() && q.cmplt(IVec2::splat(32)).all() { old[(q.y * 32 + q.x) as usize] } else { UNKNOWN }; }
        r.at = at;
    }
    let filter = avian3d::prelude::SpatialQueryFilter::default();
    // New places first, then all of them again in turn, for doors that open and lifts that move.
    let again = r.next;
    r.next = (r.next + 32) % 1024;
    for i in 0..1024 {
        if r.high[i] != UNKNOWN && !(again..again + 32).contains(&i) { continue; }
        let from = vec3((at.x + i as i32 % 32) as f32 + 0.5, p.y + 60.0, (at.y + i as i32 / 32) as f32 + 0.5);
        r.high[i] = space.cast_ray(from, Dir3::NEG_Y, 200.0, true, &filter).map_or(OPEN, |h| from.y - h.distance);
    }
}
#[derive(Resource, Default)]
struct Sims(Mutex<Done>);
#[derive(Default)]
struct Done {
    seen: HashMap<Entity, (f32, u32, Vec3)>,
    pipes: HashMap<AssetId<Shader>, CachedComputePipelineId>,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Cache>().init_resource::<Roof>().add_plugins(bevy::render::extract_resource::ExtractResourcePlugin::<Roof>::default()).add_systems(PostUpdate, roofs.after(bevy::transform::TransformSystems::Propagate)).add_plugins(MaterialPlugin::<FxMat>::default()).add_systems(PostUpdate, (advance, ribbons).after(bevy::transform::TransformSystems::Propagate));
    let Some(r) = app.get_sub_app_mut(RenderApp) else { return };
    r.init_resource::<Jobs>().init_resource::<Sims>().add_systems(ExtractSchedule, extract).add_systems(Core3d, simulate.after(Core3dSystems::Prepass).before(Core3dSystems::MainPass));
}

fn extract(q: Extract<Query<(Entity, &Emitter, &GlobalTransform, &InheritedVisibility)>>, cam: Extract<Query<&GlobalTransform, With<MainCamera>>>, mut out: ResMut<Jobs>) {
    let _ = &cam;
    out.0.clear();
    out.0.extend(q.iter().filter(|q| q.3.get()).map(|(entity, e, g, _)| Job { entity, def: e.def.clone(), buffer: e.buffer.clone(), clock: e.clock, total: e.total, seed: e.seed, world: g.to_matrix(), vel: e.vel, user: e.user, attract: e.attract }));
}

fn sim_layout() -> BindGroupLayoutDescriptor {
    BindGroupLayoutDescriptor::new("ultra_fx", &BindGroupLayoutEntries::sequential(ShaderStages::COMPUTE, (uniform_buffer_sized(false, None), storage_buffer_sized(false, None), texture_depth_2d())))
}

fn simulate(view: ViewQuery<(&ExtractedView, Option<&ViewPrepassTextures>)>, jobs: Res<Jobs>, sims: Res<Sims>, roof: Res<Roof>, cache: Res<PipelineCache>, device: Res<RenderDevice>, buffers: Res<RenderAssets<GpuShaderBuffer>>, mut blank: Local<Option<TextureView>>, mut ctx: RenderContext) {
    if jobs.0.is_empty() {
        return;
    }
    let (view, prepass) = view.into_inner();
    let blank = blank.get_or_insert_with(|| {
        device.create_texture(&TextureDescriptor { label: None, size: Extent3d::default(), mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: TextureFormat::Depth32Float, usage: TextureUsages::TEXTURE_BINDING, view_formats: &[] }).create_view(&TextureViewDescriptor::default())
    });
    let depth = prepass.and_then(|p| p.depth_only_view()).unwrap_or(blank);
    let cam = view.world_from_view.to_matrix();
    let clip = view.clip_from_view * cam.inverse();
    let mut done = sims.0.lock().unwrap_or_else(|e| e.into_inner());
    let live: std::collections::HashSet<Entity> = jobs.0.iter().map(|j| j.entity).collect();
    done.seen.retain(|e, _| live.contains(e));
    for j in &jobs.0 {
        let d = &j.def;
        let id = *done.pipes.entry(d.sim.id()).or_insert_with(|| cache.queue_compute_pipeline(ComputePipelineDescriptor { label: Some("ultra_fx".into()), layout: vec![sim_layout()], shader: d.sim.clone(), entry_point: Some("main".into()), ..default() }));
        // Until the shader and buffer are ready the effect waits, so no births are lost.
        let (Some(pipe), Some(buf)) = (cache.get_compute_pipeline(id), buffers.get(&j.buffer)) else { continue };
        let pos = j.world.w_axis.truncate();
        let (t0, n0, p0) = done.seen.get(&j.entity).copied().unwrap_or((0.0, 0, pos - j.vel * j.clock.min(0.05)));
        let span = j.clock - t0;
        if span <= 0.0 {
            continue;
        }
        done.seen.insert(j.entity, (j.clock, j.total, pos));
        // Catches up in small steps after frames that were simulated without being drawn.
        let steps = ((span / 0.034).ceil() as u32).clamp(1, 90);
        let births = j.total.wrapping_sub(n0).min(d.max * 4);
        let mut born = 0;
        for s in 0..steps {
            let (a, b) = (s as f32 / steps as f32, (s + 1) as f32 / steps as f32);
            let want = (births as f32 * b).round() as u32;
            let count = (want - born).min(d.max);
            let mut m = j.world;
            m.w_axis = p0.lerp(pos, b).extend(1.0);
            let mut u: Vec<u32> = Vec::with_capacity(160);
            let mut f = |v: &[f32]| u.extend(v.iter().map(|x| x.to_bits()));
            f(&m.to_cols_array());
            f(&p0.lerp(pos, a).extend(0.0).to_array());
            f(&j.vel.extend(0.0).to_array());
            f(&[t0 + span * b, span / steps as f32]);
            u.extend([n0.wrapping_add(born) % d.max, count, d.max, j.seed, d.shape, d.flags]);
            let mut f = |v: &[f32]| u.extend(v.iter().map(|x| x.to_bits()));
            f(&d.shape_a.to_array());
            f(&[d.life.x, d.life.y, d.speed.x, d.speed.y, d.size.x, d.size.y, d.spin.x, d.spin.y, d.spread, d.drag, d.bounce, d.inherit]);
            f(&d.gravity.extend(0.0).to_array());
            f(&d.turb.extend(0.0).to_array());
            f(&match (d.attract, j.attract) { (Some((_, k)), Some(p)) => p.extend(k), (Some((p, k)), None) => if d.flags & 1 != 0 { p.extend(k) } else { j.world.transform_point3(p).extend(k) }, _ => Vec4::ZERO }.to_array());
            f(&clip.to_cols_array());
            f(&clip.inverse().to_cols_array());
            j.user.iter().for_each(|v| f(&v.to_array()));
            if d.flags & 8 != 0 { f(&[roof.at.x as f32, roof.at.y as f32, 0.0, 0.0]); f(&roof.high); }
            born = want;
            let ub = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("ultra_fx"), contents: bytemuck::cast_slice(&u), usage: BufferUsages::UNIFORM });
            let group = device.create_bind_group("ultra_fx", &cache.get_bind_group_layout(&sim_layout()), &BindGroupEntries::sequential((ub.as_entire_binding(), buf.buffer.as_entire_binding(), depth)));
            let mut pass = ctx.command_encoder().begin_compute_pass(&ComputePassDescriptor { label: Some("ultra_fx"), timestamp_writes: None });
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(d.max.div_ceil(64), 1, 1);
        }
    }
}

// ---------------------------------------------------------------- ribbons

/// A strip of geometry following an entity: tracers, sword arcs, tyre marks, missile smoke.
#[derive(Component)]
pub struct Ribbon {
    pub follow: Option<Entity>,
    pub offset: Vec3,
    pub width: Vec2,
    pub life: f32,
    pub step: f32,
    /// Fixed facing (such as up for ground marks); otherwise it turns to the camera.
    pub normal: Option<Vec3>,
    pub color: Vec4,
    pts: std::collections::VecDeque<(Vec3, f32, f32)>,
    along: f32,
}

impl Ribbon {
    pub fn new(follow: Entity, offset: Vec3, width: Vec2, life: f32, normal: Option<Vec3>, color: Vec4) -> Self {
        Ribbon { follow: Some(follow), offset, width, life, step: (width.x.max(width.y) * 0.5).clamp(0.02, 1.0), normal, color, pts: default(), along: 0.0 }
    }
}

pub fn ribbons(time: Res<Time>, cam: Query<&GlobalTransform, With<MainCamera>>, tf: Query<&GlobalTransform, Without<Ribbon>>, mut q: Query<(Entity, &mut Ribbon, &Mesh3d)>, mut meshes: ResMut<Assets<Mesh>>, mut commands: Commands) {
    let now = time.elapsed_secs();
    if time.delta_secs() <= 0.0 {
        return;
    }
    let eye = cam.single().map_or(Vec3::ZERO, |c| c.translation());
    for (id, mut r, mesh) in &mut q {
        match r.follow.and_then(|f| tf.get(f).ok()) {
            Some(g) => {
                let p = g.transform_point(r.offset);
                let far = r.pts.back().is_none_or(|l| l.0.distance(p) > r.step);
                if far {
                    r.along += r.pts.back().map_or(0.0, |l| l.0.distance(p));
                    let a = r.along;
                    r.pts.push_back((p, now, a));
                }
            }
            None => r.follow = None,
        }
        while r.pts.front().is_some_and(|p| now - p.1 > r.life) || r.pts.len() > 1024 {
            r.pts.pop_front();
        }
        if r.follow.is_none() && r.pts.is_empty() {
            commands.entity(id).despawn();
            continue;
        }
        let n = r.pts.len();
        let (mut pos, mut nrm, mut uv, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for i in 0..n {
            let (p, t, a) = r.pts[i];
            let d = (r.pts[(i + 1).min(n - 1)].0 - r.pts[i.saturating_sub(1)].0).normalize_or(Vec3::X);
            let up = r.normal.unwrap_or_else(|| (eye - p).normalize_or(Vec3::Y));
            let side = d.cross(up).normalize_or(Vec3::Y);
            let k = 1.0 - ((now - t) / r.life).clamp(0.0, 1.0);
            let w = r.width.y + (r.width.x - r.width.y) * k;
            for s in [-0.5f32, 0.5] {
                pos.push((p + side * w * s).to_array());
                nrm.push(up.to_array());
                uv.push([s + 0.5, a]);
                col.push([r.color.x, r.color.y, r.color.z, r.color.w * k]);
            }
            if i > 0 {
                let b = i as u32 * 2;
                idx.extend([b - 2, b - 1, b + 1, b - 2, b + 1, b]);
            }
        }
        if n < 2 {
            // Empty meshes are invalid; keep a degenerate triangle.
            pos = vec![[0.0; 3]; 3];
            nrm = vec![[0.0, 1.0, 0.0]; 3];
            uv = vec![[0.0; 2]; 3];
            col = vec![[0.0; 4]; 3];
            idx = vec![0, 1, 2];
        }
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::RENDER_WORLD);
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
        m.insert_indices(Indices::U32(idx));
        let _ = meshes.insert(&mesh.0, m);
    }
}
