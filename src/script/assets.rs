//! Turns asset definitions (Luau tables) into engine objects, building each one once.
use super::{geo_api::G, opts::*};
use crate::mat::{self, Blend, Mat, MatSpec};
use crate::tex::{self, RawImage, TexSet, TexSpec};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::render_resource::Face;
use mlua::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use ugeo::Geo;

#[derive(Resource, Default)]
pub struct Assets_ {
    pub textures: HashMap<String, TexSet>,
    pub materials: HashMap<String, Mat>,
    pub mat_specs: HashMap<String, MatSpec>,
    pub models: HashMap<String, Arc<Model>>,
    pub raw: HashMap<String, RawImage>,
    pub images: HashMap<(String, bool), Handle<Image>>,
    /// Definitions registered from code rather than files.
    pub inline: HashMap<String, MatSpec>,
}

pub struct Part {
    /// Most detailed first.
    pub lods: Vec<Handle<Mesh>>,
    pub tris: Vec<usize>,
    pub mat: String,
}

pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    pub tf: Transform,
    pub parts: Vec<Part>,
}

pub struct Model {
    pub nodes: Vec<Node>,
    /// Distance at which each LOD after the first takes over, at scale 1.
    pub ranges: Vec<f32>,
    pub cull: f32,
    pub min: Vec3,
    pub max: Vec3,
    /// Whole model in its own space, for colliders and fracture.
    pub geo: Arc<Geo>,
    pub shape: Option<String>,
    pub shadows: bool,
    pub skeleton: Option<Arc<crate::anim::Skeleton>>,
    pub clips: Vec<String>,
}

pub fn to_mesh(g: &Geo, bones: Option<&crate::anim::Skeleton>) -> Mesh {
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    let v3 = |v: &Vec<Vec3>| v.iter().map(|p| p.to_array()).collect::<Vec<_>>();
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, v3(&g.pos));
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, v3(&g.nrm));
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, g.uv.iter().map(|p| p.to_array()).collect::<Vec<_>>());
    if g.mask.iter().any(|m| *m != ugeo::geo::NEUTRAL_MASK) {
        m.insert_attribute(Mesh::ATTRIBUTE_UV_1, g.mask.iter().map(|p| p.to_array()).collect::<Vec<_>>());
    }
    if g.col.iter().any(|c| *c != Vec4::ONE) {
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, g.col.iter().map(|p| p.to_array()).collect::<Vec<_>>());
    }
    if let Some(sk) = bones {
        let map: Vec<u16> = g.bones.iter().map(|b| sk.index(b).unwrap_or(0) as u16).collect();
        let (j, w) = if g.is_skinned() { (g.joints.iter().map(|j| j.map(|k| map.get(k as usize).copied().unwrap_or(0))).collect(), g.weights.iter().map(|w| w.to_array()).collect()) } else { (vec![[0u16; 4]; g.pos.len()], vec![[1.0f32, 0.0, 0.0, 0.0]; g.pos.len()]) };
        m.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(j));
        m.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, w);
    }
    m.insert_indices(if g.pos.len() < 65536 { Indices::U16(g.idx.iter().map(|i| *i as u16).collect()) } else { Indices::U32(g.idx.clone()) });
    m
}

// ---------------------------------------------------------------- textures

/// Reads `files/...` as a GPU image.
pub fn file_image(world: &mut World, path: &str, srgb: bool, clamp: bool) -> LuaResult<Handle<Image>> {
    let key = (format!("{path}{clamp}"), srgb);
    if let Some(h) = world.resource::<Assets_>().images.get(&key) {
        return Ok(h.clone());
    }
    let p = super::game_file(world, path)?;
    let im = image::open(&p).map_err(|e| LuaError::runtime(format!("{path}: {e}")))?.to_rgba8();
    let (w, h) = im.dimensions();
    let h_ = world.resource_mut::<Assets<Image>>().add(tex::image(im.pixels().map(|p| p.0).collect(), w, h, srgb, clamp));
    world.resource_mut::<Assets_>().images.insert(key, h_.clone());
    Ok(h_)
}

pub fn raw_image(world: &mut World, path: &str) -> LuaResult<RawImage> {
    if let Some(r) = world.resource::<Assets_>().raw.get(path) {
        return Ok(r.clone());
    }
    let p = super::game_file(world, path)?;
    let r = tex::load_raw(&p).map_err(LuaError::runtime)?;
    world.resource_mut::<Assets_>().raw.insert(path.into(), r.clone());
    Ok(r)
}

/// Builds a texture set from a definition: procedural `code`, or image files per map.
pub fn build_texture(world: &mut World, what: &str, t: LuaTable) -> LuaResult<TexSet> {
    let o = Opts::new(Some(t), what);
    let mut size = o.get::<V2>("size")?.map_or(vec2(1024.0, 1024.0), |v| v.0).as_uvec2();
    // Smaller textures for slow machines: ULTRA_TEXTURES=512.
    if let Some(m) = std::env::var("ULTRA_TEXTURES").ok().and_then(|v| v.parse::<u32>().ok()) {
        let k = (size.max_element().div_ceil(m.max(16))).max(1);
        size = (size / k).max(UVec2::splat(4));
    }
    let clamp = o.flag("clamp", false)?;
    let relief = o.f("relief", 0.02)?;
    let mut set = TexSet { size, clamp, ..default() };
    if let Some(code) = o.s("code")? {
        let uniforms = uniforms(o.get("uniforms")?, what, 16)?;
        let mut inputs = Vec::new();
        if let Some(i) = o.get::<LuaTable>("inputs")? {
            for p in i.pairs::<String, String>() {
                let (k, v) = p?;
                ident(&k, what)?;
                inputs.push((k, raw_image(world, &v)?));
            }
        }
        if let Some(t) = o.get::<LuaTable>("text")? {
            for p in t.pairs::<String, LuaTable>() {
                let (k, v) = p?;
                ident(&k, what)?;
                let to = Opts::new(Some(v), format!("{what} text `{k}`"));
                let res = to.get::<V2>("res")?.map_or(vec2(1024.0, 256.0), |v| v.0).clamp(Vec2::splat(16.0), Vec2::splat(4096.0)).as_uvec2();
                let face = crate::ui::font_file(world, &to.s("font")?.unwrap_or("title".into()))?;
                inputs.push((k, tex::text(&to.text("text")?, res.x, res.y, to.f("size", 0.6)?, to.f("align", 0.5)?, &face)));
                to.finish()?;
            }
        }
        {
            if inputs.len() > 4 {
                return err(format!("{what}: at most 4 inputs"));
            }
        }
        let spec = TexSpec { size, code, functions: o.text("functions")?, uniforms, relief, clamp, inputs };
        o.finish()?;
        return tex::bake(world, &spec).map_err(|e| LuaError::runtime(format!("{what}: texture code did not compile\n{}", focus(&e))));
    }
    let mut any = false;
    for (k, srgb) in [("albedo", true), ("normal", false), ("orm", false), ("emissive", true)] {
        if let Some(p) = o.s(k)? {
            any = true;
            let h = file_image(world, &p, srgb, clamp)?;
            if k == "albedo" { set.average = file_average(world, &p)?; set.id = crate::gpu::hash(set.average.to_array().map(f32::to_bits)); }
            match k { "albedo" => set.albedo = Some(h), "normal" => set.normal = Some(h), "orm" => set.orm = Some(h), _ => set.emissive = Some(h) }
        }
    }
    if let Some(p) = o.s("height")? {
        any = true;
        let r = raw_image(world, &p)?;
        let h: Vec<f32> = r.data.iter().map(|p| p[0]).collect();
        let n = tex::normals(&h, r.size.x, r.size.y, relief, clamp);
        set.normal = Some(world.resource_mut::<Assets<Image>>().add(tex::image(n, r.size.x, r.size.y, false, clamp)));
    }
    o.finish()?;
    if !any {
        return err(format!("{what}: a texture needs `code` (WGSL) or image files in `albedo`, `normal`, `orm`, `emissive` or `height`"));
    }
    Ok(set)
}

/// The mean colour of an image file, which is all that bounced light needs of it.
fn file_average(world: &mut World, id: &str) -> LuaResult<Vec3> {
    let r = raw_image(world, id)?;
    let n = (r.data.len() / 4096).max(1);
    Ok(r.data.iter().step_by(n).fold(Vec3::ZERO, |s, p| s + vec3(p[0], p[1], p[2])) / r.data.len().div_ceil(n).max(1) as f32)
}

/// Shader compilers print the whole surrounding library; keep the part about the user's code.
pub fn focus(e: &str) -> String {
    e.lines().filter(|l| !l.trim().is_empty()).take(24).collect::<Vec<_>>().join("\n")
}

pub fn texture(world: &mut World, id: &str) -> LuaResult<TexSet> {
    if let Some(t) = world.resource::<Assets_>().textures.get(id) {
        return Ok(t.clone());
    }
    let set = if id.starts_with("files/") {
        let average = file_average(world, id)?;
        TexSet { albedo: Some(file_image(world, id, true, false)?), average, id: crate::gpu::hash(average.to_array().map(f32::to_bits)), ..default() }
    } else {
        let t = super::load_def(world, "textures", id)?;
        build_texture(world, &format!("textures/{id}"), t)?
    };
    world.resource_mut::<Assets_>().textures.insert(id.into(), set.clone());
    Ok(set)
}

// ---------------------------------------------------------------- materials

pub fn material_spec(world: &mut World, what: &str, t: LuaTable) -> LuaResult<MatSpec> {
    let t = super::with_base(world, "materials", what, t)?;
    let o = Opts::new(Some(t), what);
    let d = MatSpec::default();
    let maps = match o.get::<LuaValue>("texture")? {
        None => TexSet::default(),
        Some(LuaValue::String(s)) => texture(world, &s.to_string_lossy())?,
        Some(LuaValue::Table(t)) => build_texture(world, &format!("{what} texture"), t)?,
        Some(v) => return err(format!("{what}: `texture` must be a texture name or a definition table, got {}", describe(&v))),
    };
    let has_maps = maps.albedo.is_some() || maps.orm.is_some();
    let color = o.get::<Col>("color")?.map_or(Vec4::ONE, |c| c.0);
    let alpha = o.f("alpha", color.w)?;
    let transmission = o.f("transmission", 0.0)?;
    let blend = match o.s("blend")?.as_deref() {
        None => if maps.has_alpha { Blend::Clip } else if alpha < 1.0 { Blend::Alpha } else { Blend::Opaque },
        Some("opaque") => Blend::Opaque,
        Some("clip") => Blend::Clip,
        Some("alpha") => Blend::Alpha,
        Some("add") => Blend::Add,
        Some("multiply") => Blend::Multiply,
        Some("premultiplied") => Blend::Premultiplied,
        Some(b) => return err(unknown(&format!("{what} blend"), b, ["opaque", "clip", "alpha", "add", "multiply", "premultiplied"].into_iter())),
    };
    let side = o.s("side")?;
    let mut textures = Vec::new();
    if let Some(t) = o.get::<LuaTable>("textures")? {
        for p in t.pairs::<String, LuaValue>() {
            let (k, v) = p?;
            ident(&k, what)?;
            let h = match &v {
                LuaValue::String(s) => {
                    let s = s.to_string_lossy();
                    // "bricks:normal" picks one map of a set.
                    let (id, map) = s.rsplit_once(':').unwrap_or((&s, "albedo"));
                    let set = texture(world, id)?;
                    let h = match map { "albedo" => set.albedo, "normal" | "height" => set.normal, "orm" => set.orm, "emissive" => set.emissive, m => return err(unknown(&format!("{what} texture map"), m, ["albedo", "normal", "height", "orm", "emissive"].into_iter())) }.ok_or_else(|| LuaError::runtime(format!("{what}: texture `{id}` has no {map} map")))?;
                    (h, set.clamp)
                }
                v => return err(format!("{what}: textures.{k} must be a texture name, got {}", describe(v))),
            };
            textures.push((k, h.0, h.1));
        }
        textures.sort_by(|a, b| a.0.cmp(&b.0));
        if textures.len() > mat::MAX_USER_TEXTURES {
            return err(format!("{what}: at most {} extra textures", mat::MAX_USER_TEXTURES));
        }
    }
    let s = MatSpec {
        color: color.truncate().extend(alpha),
        rough: o.f("rough", if has_maps { 1.0 } else { d.rough })?,
        metal: o.f("metal", if maps.orm.is_some() { 1.0 } else { 0.0 })?,
        normal: o.f("normal", 1.0)?,
        ao: o.f("ao", 1.0)?,
        size: o.f("size", 1.0)?,
        triplanar: o.flag("triplanar", false)?,
        own_space: match o.s("space")?.as_deref() { None | Some("world") => false, Some("object") => true, Some(k) => return err(unknown("space", k, ["world", "object"].into_iter())) },
        weather: o.flag("weather", true)?,
        parallax: o.f("parallax", 0.0)?,
        untile: o.f("untile", 0.0)?,
        emissive: o.col("emissive", if maps.emissive.is_some() { Vec3::ONE } else { Vec3::ZERO })? * o.f("glow", 1.0)?,
        wind: o.f("wind", 0.0)?,
        unlit: o.flag("unlit", false)?,
        blend,
        double_sided: match side.as_deref() { None | Some("front") | Some("back") => false, Some("double") => true, Some(x) => return err(unknown(&format!("{what} side"), x, ["front", "back", "double"].into_iter())) },
        cull: Some(if side.as_deref() == Some("back") { Face::Front } else { Face::Back }),
        reflectance: o.f("reflectance", d.reflectance)?,
        clearcoat: o.f("clearcoat", 0.0)?,
        clearcoat_rough: o.f("clearcoatRough", d.clearcoat_rough)?,
        transmission,
        thickness: o.f("thickness", if transmission > 0.0 { 0.1 } else { 0.0 })?,
        ior: o.f("ior", d.ior)?,
        absorb: match o.get::<Col>("absorb")? { Some(c) => Some((c.0.truncate(), o.f("absorbDistance", 1.0)?)), None => { o.allow(&["absorbDistance"]); None } },
        subsurface: o.f("subsurface", 0.0)?,
        anisotropy: o.f("anisotropy", 0.0)?,
        anisotropy_angle: o.f("anisotropyAngle", 0.0)?,
        depth_bias: o.f("depthBias", 0.0)?,
        fog: o.flag("fog", true)?,
        maps,
        average: o.col("average", Vec3::ONE)?,
        textures,
        uniforms: uniforms(o.get("uniforms")?, what, mat::MAX_UNIFORMS)?,
        vertex: o.text("vertex")?,
        surface: o.text("surface")?,
        light: o.text("light")?,
        functions: o.text("functions")?,
    };
    o.finish()?;
    mat::check(&s).map_err(|e| LuaError::runtime(format!("{what}: shader error in {e}")))?;
    Ok(s)
}

/// `"#ff8800"`, or `"#ff8800 rough=0.3 metal=1 glow=2"`.
fn quick_material(lua: &Lua, id: &str) -> LuaResult<Option<MatSpec>> {
    let mut it = id.split_whitespace();
    let Some(first) = it.next() else { return Ok(Some(MatSpec { color: vec4(0.6, 0.6, 0.62, 1.0), ..default() })) };
    let Ok(c) = Col::from_lua(LuaValue::String(lua.create_string(first)?), lua) else { return Ok(None) };
    let mut m = MatSpec { color: c.0, ..default() };
    for kv in it {
        let v = |s: &str| s.parse::<f32>().map_err(|_| LuaError::runtime(format!("material \"{id}\": `{kv}` should be name=number")));
        match kv.split_once('=') {
            Some(("rough", x)) => m.rough = v(x)?,
            Some(("metal", x)) => m.metal = v(x)?,
            Some(("glow", x)) => m.emissive = c.0.truncate() * v(x)?,
            Some(("clearcoat", x)) => m.clearcoat = v(x)?,
            Some(("alpha", x)) => { m.color.w = v(x)?; m.blend = Blend::Alpha }
            Some(("transmission", x)) => { m.transmission = v(x)?; m.thickness = 0.1 }
            _ => return err(unknown(&format!("material \"{id}\""), kv.split('=').next().unwrap_or(kv), ["rough", "metal", "glow", "clearcoat", "alpha", "transmission"].into_iter())),
        }
    }
    Ok(Some(m))
}

pub fn material(world: &mut World, lua: &Lua, id: &str) -> LuaResult<Mat> {
    if let Some(m) = world.resource::<Assets_>().materials.get(id) {
        return Ok(m.clone());
    }
    let inline = world.resource::<Assets_>().inline.get(id).cloned();
    let spec = match inline {
        Some(s) => s,
        None => match quick_material(lua, id)? {
            // Some materials are called like a colour, such as "gold"; those are meant then.
            Some(s) if !(id.chars().all(char::is_alphanumeric) && super::list(world, "materials").iter().any(|m| m == id)) => s,
            // The name of a texture is enough for a plain surface covered with it.
            _ if !super::list(world, "materials").iter().any(|m| m == id) && super::list(world, "textures").iter().any(|m| m == id) => {
                let t = lua.create_table()?;
                t.set("texture", id)?; t.set("size", 2.0)?; t.set("triplanar", true)?; t.set("untile", 0.5)?;
                material_spec(world, &format!("textures/{id}"), t)?
            }
            _ => {
                let t = super::load_def(world, "materials", id)?;
                material_spec(world, &format!("materials/{id}"), t)?
            }
        },
    };
    let m = mat::create(world, id, &spec);
    let mut a = world.resource_mut::<Assets_>();
    a.materials.insert(id.into(), m.clone());
    a.mat_specs.insert(id.into(), spec);
    Ok(m)
}

const MATERIAL_KEYS: &[&str] = &[
    "base", "color", "alpha", "rough", "metal", "texture", "size", "triplanar", "space", "untile", "parallax", "normal", "ao", "emissive", "glow", "blend", "side", "wind", "clearcoat", "clearcoatRough",
    "reflectance", "transmission", "thickness", "ior", "absorb", "absorbDistance", "subsurface", "anisotropy", "anisotropyAngle", "unlit", "fog", "depthBias", "uniforms", "textures", "vertex", "surface", "light", "functions", "average",
];

/// What stands in for a model's own materials.
pub enum Swap {
    Own,
    All(String),
    Each(HashMap<String, String>),
}

impl Swap {
    pub fn of(&self, slot: &str) -> String {
        match self { Swap::Own => slot.into(), Swap::All(s) => s.clone(), Swap::Each(m) => m.get(slot).cloned().unwrap_or(slot.into()) }
    }
}

/// Reads the `material` of an entity: a name, a definition written in place, or one of those for each of
/// the materials the model has (`slots`).
pub fn swap(world: &mut World, v: Option<&LuaValue>, slots: &[String]) -> LuaResult<Swap> {
    let mut one = |world: &mut World, v: &LuaValue| -> LuaResult<String> {
        match v {
            LuaValue::String(s) => Ok(s.to_string_lossy()),
            LuaValue::Table(t) => {
                let id = format!("in place {:x}", crate::gpu::hash(&params_key(&Some(t.clone()))?));
                if !world.resource::<Assets_>().inline.contains_key(&id) {
                    let s = material_spec(world, "material", t.clone())?;
                    world.resource_mut::<Assets_>().inline.insert(id.clone(), s);
                }
                Ok(id)
            }
            v => err(format!("a material is a name, a colour like \"#8a8d90 rough=0.4\" or a table such as {{ base = \"lava\" }}, got {}", describe(v))),
        }
    };
    let t = match v { None | Some(LuaValue::Nil) => return Ok(Swap::Own), Some(LuaValue::Table(t)) => t, Some(v) => return Ok(Swap::All(one(world, v)?)) };
    let mut each = HashMap::new();
    for p in t.pairs::<LuaValue, LuaValue>() {
        let (k, x) = p?;
        let LuaValue::String(k) = k else { return err("material: expected names as keys, as in { wood = \"lava\" }") };
        let k = k.to_string_lossy();
        if slots.contains(&k) { each.insert(k, one(world, &x)?); continue; }
        if MATERIAL_KEYS.contains(&k.as_str()) { return Ok(Swap::All(one(world, v.unwrap())?)); }
        return err(if slots.iter().all(|s| s.is_empty()) { format!("material: \"{k}\" is neither a key of a material nor a material of this model, which has no named ones") } else { unknown("material of this model", &k, slots.iter().map(String::as_str)) });
    }
    Ok(Swap::Each(each))
}

// ---------------------------------------------------------------- models

/// A stable name for a parameter table, so each variation is built once.
pub fn params_key(t: &Option<LuaTable>) -> LuaResult<String> {
    let Some(t) = t else { return Ok(String::new()) };
    let mut v = Vec::new();
    for p in t.pairs::<LuaValue, LuaValue>() {
        let (k, x) = p?;
        let x = match &x {
            LuaValue::Table(t) => format!("{{{}}}", params_key(&Some(t.clone()))?),
            LuaValue::Vector(p) => format!("{:?}", [p.x(), p.y(), p.z()]),
            LuaValue::Function(_) | LuaValue::UserData(_) => return err("model params must be plain values (numbers, strings, vectors, tables)"),
            x => x.to_string()?,
        };
        v.push(format!("{}={x}", k.to_string()?));
    }
    v.sort();
    Ok(v.join("&"))
}

/// Default switch distances: each LOD takes over when the model fills less of the screen.
fn auto_lods(tris: usize) -> Vec<(f32, f32)> {
    match tris {
        0..400 => vec![],
        400..2000 => vec![(0.35, 0.10)],
        2000..12000 => vec![(0.4, 0.30), (0.12, 0.09)],
        _ => vec![(0.45, 0.50), (0.18, 0.20), (0.06, 0.07), (0.02, 0.025)],
    }
}

struct Collect {
    nodes: Vec<(String, Option<usize>, Transform, Geo)>,
}

impl Collect {
    /// Accepts a Geo, a list of Geos, or named nodes `{geo=..., pos=..., children={...}}`.
    fn node(&mut self, what: &str, name: &str, parent: Option<usize>, v: LuaValue) -> LuaResult<()> {
        match &v {
            LuaValue::UserData(u) if u.is::<G>() => self.nodes.push((name.into(), parent, Transform::IDENTITY, u.borrow::<G>()?.0.clone())),
            LuaValue::UserData(_) => return err(format!("{what}: `{name}` is {}, but a model part must be a Geo. Call :geo() on poly and sdf shapes", describe(&v))),
            LuaValue::Table(t) if t.raw_len() > 0 => {
                let mut g = Geo::new();
                for x in t.sequence_values::<LuaValue>() {
                    let x = x?;
                    let LuaValue::UserData(u) = &x else { return err(format!("{what}: `{name}` is a list, so every entry must be a Geo; got {}", describe(&x))) };
                    if !u.is::<G>() {
                        return err(format!("{what}: `{name}` contains {}. Call :geo() on poly and sdf shapes", describe(&x)));
                    }
                    g.merge(&u.borrow::<G>()?.0);
                }
                self.nodes.push((name.into(), parent, Transform::IDENTITY, g));
            }
            LuaValue::Table(t) => {
                let is_node = ["geo", "pos", "rot", "scale", "children"].iter().any(|k| t.contains_key(*k).unwrap_or(false));
                if !is_node {
                    let i = self.nodes.len();
                    self.nodes.push((name.into(), parent, Transform::IDENTITY, Geo::new()));
                    let mut kids: Vec<(String, LuaValue)> = t.pairs::<String, LuaValue>().collect::<LuaResult<_>>()?;
                    kids.sort_by(|a, b| a.0.cmp(&b.0));
                    for (k, x) in kids {
                        self.node(what, &k, Some(i), x)?;
                    }
                    return Ok(());
                }
                let o = Opts::new(Some(t.clone()), format!("{what} node `{name}`"));
                let tf = Transform { translation: o.v3("pos", Vec3::ZERO)?, rotation: o.get::<Rot>("rot")?.map_or(Quat::IDENTITY, |r| r.0), scale: o.v3("scale", Vec3::ONE)? };
                let i = self.nodes.len();
                match o.get::<LuaValue>("geo")? {
                    Some(g) => { self.node(what, name, parent, g)?; self.nodes[i].2 = tf; }
                    None => self.nodes.push((name.into(), parent, tf, Geo::new())),
                }
                if let Some(c) = o.get::<LuaTable>("children")? {
                    let mut kids: Vec<(String, LuaValue)> = c.pairs::<String, LuaValue>().collect::<LuaResult<_>>()?;
                    kids.sort_by(|a, b| a.0.cmp(&b.0));
                    for (k, x) in kids {
                        self.node(what, &k, Some(i), x)?;
                    }
                }
                o.finish()?;
            }
            v => return err(format!("{what}: build() must return a Geo, a list of Geos, or a table of named parts; got {}", describe(v))),
        }
        Ok(())
    }
}

type Nodes = Vec<(String, Option<usize>, Transform, Geo)>;

/// Everything about a model that is slow to work out: meshes per part and detail level.
struct Shape {
    nodes: Vec<(String, Option<usize>, Transform, Vec<(String, Vec<Geo>)>)>,
    whole: Geo,
    ranges: Vec<f32>,
}

impl Shape {
    /// Raised whenever building or this layout changes, so old files are not used.
    const VERSION: u64 = 2;

    fn save(&self, path: &std::path::Path) {
        let mut w = ugeo::store::Writer::default();
        w.num(Self::VERSION);
        w.num(self.nodes.len() as u64);
        for (name, parent, tf, parts) in &self.nodes {
            w.text(name);
            w.num(parent.map_or(0, |p| p as u64 + 1));
            w.floats(tf.translation.to_array().into_iter().chain(tf.rotation.to_array()).chain(tf.scale.to_array()).collect::<Vec<_>>().into_iter());
            w.num(parts.len() as u64);
            for (mat, levels) in parts {
                w.text(mat);
                w.num(levels.len() as u64);
                levels.iter().for_each(|g| w.geo(g));
            }
        }
        w.geo(&self.whole);
        w.floats(self.ranges.iter().copied());
        // Written aside and moved into place, so another process never reads half a file. A cache
        // that cannot be written only costs time.
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let _ = path.parent().map(std::fs::create_dir_all);
        if std::fs::write(&tmp, &w.0).is_err() || std::fs::rename(&tmp, path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }

    fn load(path: &std::path::Path) -> Option<Shape> {
        let b = std::fs::read(path).ok()?;
        // Marks it as in use, for trimming and for exports.
        let _ = std::fs::File::options().write(true).open(path).and_then(|f| f.set_modified(std::time::SystemTime::now()));
        let mut r = ugeo::store::Reader(&b);
        if r.num()? != Self::VERSION { return None; }
        let nodes = (0..r.count(8)?).map(|_| {
            let name = r.text()?;
            let parent = r.num()?.checked_sub(1).map(|p| p as usize);
            let f = r.floats()?;
            if f.len() != 10 { return None; }
            let tf = Transform { translation: vec3(f[0], f[1], f[2]), rotation: Quat::from_xyzw(f[3], f[4], f[5], f[6]), scale: vec3(f[7], f[8], f[9]) };
            let parts = (0..r.count(8)?).map(|_| Some((r.text()?, (0..r.count(8)?).map(|_| r.geo()).collect::<Option<Vec<_>>>()?))).collect::<Option<Vec<_>>>()?;
            Some((name, parent, tf, parts))
        }).collect::<Option<Vec<_>>>()?;
        Some(Shape { nodes, whole: r.geo()?, ranges: r.floats()? })
    }
}

/// `far` holds separately built versions for some detail levels.
pub fn finish_model(world: &mut World, what: &str, nodes: Nodes, far: &[Option<Nodes>], o: &Opts, skeleton: Option<Arc<crate::anim::Skeleton>>, clips: Vec<String>) -> LuaResult<Model> {
    let s = shape(what, nodes, far, o)?;
    upload(world, what, s, o, skeleton, clips)
}

fn shape(what: &str, nodes: Nodes, far: &[Option<Nodes>], o: &Opts) -> LuaResult<Shape> {
    // Whole model in one space.
    let mut whole = Geo::new();
    let mut world_tf: Vec<bevy::math::Affine3A> = Vec::new();
    for (_, parent, tf, g) in &nodes {
        let m = parent.map_or(bevy::math::Affine3A::IDENTITY, |p| world_tf[p]) * tf.compute_affine();
        world_tf.push(m);
        if !g.is_empty() {
            g.validate().map_err(|e| LuaError::runtime(format!("{what}: {e}")))?;
            let mut c = g.clone();
            c.transform(m);
            whole.merge(&c);
        }
    }
    let (min, max) = whole.bounds();
    let radius = ((max - min).length() * 0.5).max(0.01);
    let tris = whole.tri_count();
    let scale = o.f("lodScale", 1.0)?;
    // Distance at which the model covers a fraction of the screen height.
    let dist = |frac: f32| radius * 2.0 / (frac * 2.0 * (30f32.to_radians()).tan()) * scale;
    let lods: Vec<(f32, f32)> = match o.get::<LuaValue>("lods")? {
        None => auto_lods(tris).into_iter().map(|(r, f)| (r, dist(f))).collect(),
        Some(LuaValue::Boolean(false)) => vec![],
        Some(LuaValue::Boolean(true)) => auto_lods(tris).into_iter().map(|(r, f)| (r, dist(f))).collect(),
        Some(LuaValue::Table(t)) => t.sequence_values::<LuaTable>().map(|l| { let l = l?; Ok((if l.get::<LuaTable>(1).is_ok() { 1.0 } else { l.get::<f32>(1)? }, l.get::<f32>(2)?)) }).collect::<LuaResult<_>>().map_err(|_: LuaError| LuaError::runtime(format!("{what}: `lods` is false, or a list of {{ratio or params, distance}} such as {{{{0.4, 30}}, {{{{limbs = 8}}, 80}}}}")))?,
        Some(v) => return err(format!("{what}: `lods` must be a table or false, got {}", describe(&v))),
    };
    let mut out = Vec::new();
    for (name, parent, tf, g) in nodes {
        let mut parts = Vec::new();
        for (mat, g) in g.split_by_material() {
            let leafy = !lods.is_empty() && g.is_foliage();
            let mut levels = vec![g];
            for (i, (ratio, _)) in lods.iter().enumerate() {
                if let Some(Some(f)) = far.get(i) {
                    let g = f.iter().find(|n| n.0 == name).and_then(|n| n.3.split_by_material().into_iter().find(|m| m.0 == mat)).map(|m| m.1);
                    // A material that disappears at a distance still needs something to draw.
                    levels.push(g.unwrap_or_else(|| levels[0].simplify(0.01, 1.0, true)));
                    continue;
                }
                if leafy {
                    levels.push(levels[0].thin(*ratio));
                    continue;
                }
                // Each level starts from the full mesh so errors do not pile up.
                let l = levels[0].simplify(*ratio, 0.05 + (1.0 - ratio) * 0.1, *ratio < 0.1);
                levels.push(if l.is_empty() { levels.last().unwrap().clone() } else { l });
            }
            levels.iter_mut().for_each(|l| l.optimize());
            parts.push((mat, levels));
        }
        out.push((name, parent, tf, parts));
    }
    Ok(Shape { nodes: out, whole, ranges: lods.iter().map(|l| l.1).collect() })
}

fn upload(world: &mut World, what: &str, s: Shape, o: &Opts, skeleton: Option<Arc<crate::anim::Skeleton>>, clips: Vec<String>) -> LuaResult<Model> {
    let sk = skeleton.as_deref();
    let (min, max) = s.whole.bounds();
    let mut out = Vec::new();
    for (name, parent, tf, list) in s.nodes {
        let mut parts = Vec::new();
        for (mat, levels) in list {
            let (mut meshes, mut tris) = (Vec::new(), Vec::new());
            for l in levels {
                tris.push(l.tri_count());
                let mut m = to_mesh(&l, sk);
                if sk.is_some() {
                    m = m.with_generated_skinned_mesh_bounds().map_err(|e| LuaError::runtime(format!("{what}: {e}")))?;
                }
                meshes.push(world.resource_mut::<Assets<Mesh>>().add(m));
            }
            parts.push(Part { lods: meshes, tris, mat });
        }
        out.push(Node { name, parent, tf, parts });
    }
    Ok(Model { nodes: out, ranges: s.ranges, cull: o.f("cull", 0.0)?, min, max, geo: Arc::new(s.whole), shape: o.s("shape")?, shadows: o.flag("shadows", true)?, skeleton, clips })
}

/// Where a model's finished meshes are kept between runs. The name covers everything the result
/// depends on: the engine, the file, shared Luau code and the parameters.
fn cache_file(world: &World, id: &str, params: &str) -> Option<std::path::PathBuf> {
    use std::hash::{Hash, Hasher};
    let (root, game) = (world.get_resource::<super::Root>()?.0.clone(), world.get_resource::<super::Game>()?.dir.clone());
    let src = super::source(world, &format!("models/{id}"))?;
    // Builders that look at the running game can give a different answer each time.
    let calls = |s: &str| s.match_indices("world.").any(|(i, _)| !s[i + 6..].starts_with("modelGeo"));
    if calls(&src) || src.contains("files/") || src.contains("os.") { return None; }
    let mut h = std::hash::DefaultHasher::new();
    (Shape::VERSION, env!("CARGO_PKG_VERSION"), id, params, &src).hash(&mut h);
    let mut dirs = vec![game.join("lib"), super::library(&root).join("lib")];
    if src.contains("modelGeo") { dirs.extend([game.join("models"), super::library(&root).join("models")]); }
    for d in dirs {
        let mut f: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "luau")).collect();
        f.sort();
        for p in f { std::fs::read(p).ok().hash(&mut h); }
    }
    let name: String = id.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    Some(root.join(".ultra/cache").join(format!("{name}-{:016x}.mesh", h.finish())))
}

/// Keeps the cache under two gigabytes by dropping what was used longest ago.
pub fn trim_cache(root: &std::path::Path) {
    let mut f: Vec<_> = std::fs::read_dir(root.join(".ultra/cache")).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "mesh")).filter_map(|e| { let m = e.metadata().ok()?; Some((m.modified().ok()?, m.len(), e.path())) }).collect();
    let mut total: u64 = f.iter().map(|x| x.1).sum();
    f.sort();
    for (_, n, p) in f {
        if total <= 2_000_000_000 { break; }
        if std::fs::remove_file(p).is_ok() { total -= n; }
    }
}

/// Evaluates `build(params)` of a model definition.
pub fn build_model(world: &mut World, lua: &Lua, what: &str, def: LuaTable, params: Option<LuaTable>, cache: Option<std::path::PathBuf>) -> LuaResult<Model> {
    let o = Opts::new(Some(def), what);
    let p = lua.create_table()?;
    if let Some(d) = o.get::<LuaTable>("params")? {
        let valid: Vec<String> = d.pairs::<String, LuaValue>().map(|x| x.map(|x| x.0)).collect::<LuaResult<_>>()?;
        for x in d.pairs::<LuaValue, LuaValue>() { let (k, v) = x?; p.set(k, v)?; }
        if let Some(u) = &params {
            for x in u.pairs::<String, LuaValue>() {
                let (k, v) = x?;
                if !valid.contains(&k) { return err(unknown(&format!("{what} params"), &k, valid.iter().map(|s| s.as_str()))); }
                p.set(k, v)?;
            }
        }
    } else if params.as_ref().is_some_and(|u| !u.is_empty()) {
        return err(format!("{what} takes no params"));
    }
    let skeleton = match o.get::<LuaValue>("skeleton")? { Some(v) => Some(Arc::new(crate::anim::Skeleton::from_lua(lua, what, v, &p)?)), None => None };
    let clips = o.get::<Vec<String>>("clips")?.unwrap_or_default();
    let masks = o.flag("masks", false)?;
    let mut c = Collect { nodes: vec![] };
    if let Some(f) = o.s("file")? {
        let scale = o.f("scale", 1.0)?;
        o.allow(&["build"]);
        let path = super::game_file(world, &f)?;
        let kind = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let im = match kind.as_str() {
            "fbx" | "obj" => crate::fbx_in::import(world, &path, &f, scale)?,
            "glb" | "gltf" => crate::gltf_in::import(world, &path, &f, scale)?,
            _ => return err(format!("{what}: a model file is .glb, .gltf, .fbx or .obj, not \"{f}\"")),
        };
        let mut m = finish_model(world, what, im.nodes, &[], &o, im.skeleton, im.clips)?;
        m.clips.extend(clips);
        o.finish()?;
        return Ok(m);
    }
    let Some(b) = o.get::<LuaFunction>("build")? else { return err(format!("{what}: a model needs `build = function(p) ... return geo end` or `file = \"files/x.glb\"`")) };
    if let Some(s) = cache.as_deref().and_then(Shape::load) {
        o.allow(&["lods", "lodScale"]);
        let m = upload(world, what, s, &o, skeleton, clips)?;
        o.finish()?;
        return Ok(m);
    }
    // The builder may call back into the engine, so the world is handed over while it runs.
    let r = super::reenter(world, || b.call::<LuaValue>(p.clone()))?;
    c.node(what, "root", None, r)?;
    if c.nodes.iter().all(|n| n.3.is_empty()) {
        return err(format!("{what}: build() returned no geometry"));
    }
    let dress = |nodes: &mut Nodes| -> LuaResult<()> {
        for n in nodes.iter_mut().filter(|n| !n.3.is_empty()) {
            if let Some(sk) = &skeleton {
                sk.check_bones(what, &n.3)?;
                if !n.3.is_skinned() { n.3.bind_auto(&sk.segments(), 4.0, 3); }
            }
            if masks { n.3.bake_masks(48, 0.0); }
        }
        Ok(())
    };
    dress(&mut c.nodes)?;
    // Detail levels given as params are built again from scratch: fewer limbs instead of mangled ones.
    let mut far = Vec::new();
    if let Some(LuaValue::Table(t)) = o.get::<LuaValue>("lods")? {
        for l in t.sequence_values::<LuaTable>() {
            let Ok(over) = l?.get::<LuaTable>(1) else { far.push(None); continue };
            let q = lua.create_table()?;
            for x in p.pairs::<LuaValue, LuaValue>() { let (k, v) = x?; q.set(k, v)?; }
            for x in over.pairs::<String, LuaValue>() {
                let (k, v) = x?;
                if !p.contains_key(k.as_str())? { return err(format!("{what}: `lods` sets `{k}`, which is not in `params`")); }
                q.set(k, v)?;
            }
            let r = super::reenter(world, || b.call::<LuaValue>(q))?;
            let mut c = Collect { nodes: vec![] };
            c.node(what, "root", None, r)?;
            dress(&mut c.nodes)?;
            far.push(Some(c.nodes));
        }
    }
    let done = shape(what, c.nodes, &far, &o)?;
    if let Some(p) = &cache { done.save(p); }
    let m = upload(world, what, done, &o, skeleton, clips)?;
    o.finish()?;
    Ok(m)
}

/// Finds or builds a model by id (`tree`, `files/x.glb`) and parameters.
pub fn model(world: &mut World, lua: &Lua, id: &str, params: Option<LuaTable>) -> LuaResult<Arc<Model>> {
    let key = format!("{id}?{}", params_key(&params)?);
    if let Some(m) = world.resource::<Assets_>().models.get(&key) {
        return Ok(m.clone());
    }
    let def = if id.starts_with("files/") { let t = lua.create_table()?; t.set("file", id)?; t } else { super::load_def(world, "models", id)? };
    let file = if id.starts_with("files/") { None } else { cache_file(world, id, &params_key(&params)?) };
    let m = Arc::new(build_model(world, lua, &format!("models/{id}"), def, params, file)?);
    world.resource_mut::<Assets_>().models.insert(key, m.clone());
    Ok(m)
}
