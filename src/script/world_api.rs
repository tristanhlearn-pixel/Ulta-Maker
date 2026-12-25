//! Low-level engine functions behind the `world` and entity objects defined in `prelude.luau`.
use super::{Owned, assets, opts::*, with};
use crate::anim::{Animator, Clip, Clips, Ik, Play};
use crate::env::{self, Aa, EnvState, MainCamera, SkyKind};
use crate::mat::{self, Mat, SolidMat, WarpMat};
use avian3d::character_controller::move_and_slide::{MoveAndSlide, MoveAndSlideConfig, MoveAndSlideHitResponse};
use avian3d::prelude::*;
use bevy::camera::visibility::VisibilityRange;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::ecs::system::SystemState;
use bevy::input::{gamepad::Gamepad, mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll}};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{MeshTag, skinning::{SkinnedMesh, SkinnedMeshInverseBindposes}};
use bevy::prelude::*;
use mlua::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use ugeo::Geo;

/// Named collision layers, assigned bits on first use.
#[derive(Resource, Default)]
pub struct Layers(Vec<String>);
impl Layers {
    fn bit(&mut self, n: &str) -> LuaResult<u32> {
        if self.0.is_empty() {
            self.0.push("default".into());
        }
        if let Some(i) = self.0.iter().position(|l| l == n) {
            return Ok(1 << i);
        }
        if self.0.len() >= 32 {
            return err("at most 32 collision layers");
        }
        self.0.push(n.into());
        Ok(1 << (self.0.len() - 1))
    }
}

#[derive(Resource, Default)]
struct Contacts(Vec<(Entity, Entity, bool, bool, f32)>);
#[derive(Resource, Default)]
struct Shapes(HashMap<String, Collider>);
/// Which model an entity shows, for inspection and collider building.
#[derive(Component)]
pub struct ModelRef {
    pub id: String,
    pub model: Arc<assets::Model>,
}
#[derive(Component)]
struct Unique;
/// Character movement state.
#[derive(Component, Default)]
pub struct Walker {
    pub vy: f32,
    pub grounded: bool,
    pub ground: Vec3,
    pub air: f32,
}

#[derive(Resource)]
struct Queries {
    space: SystemState<SpatialQuery<'static, 'static>>,
    slide: SystemState<MoveAndSlide<'static, 'static>>,
}

/// Physics can still throw a body to infinity, for example when parts are forced into each other.
/// Such a body is removed with a message; left alone it would bring down the whole simulation.
#[allow(clippy::type_complexity)]
fn drop_broken_bodies(mut q: Query<(Entity, Option<&Name>, &mut Position, &mut Rotation, Option<&mut LinearVelocity>, Option<&mut AngularVelocity>, &mut Transform)>, mut c: Commands) {
    for (e, name, mut p, mut r, v, w, mut t) in &mut q {
        let fine = p.0.is_finite() && r.0.is_finite() && t.is_finite() && v.as_ref().is_none_or(|v| v.0.is_finite()) && w.as_ref().is_none_or(|w| w.0.is_finite());
        if fine { continue; }
        error!("physics lost track of \"{}\" (its position or speed became infinite), so it was removed", name.map_or("unnamed", |n| n.as_str()));
        p.0 = Vec3::ZERO;
        *r = Rotation::default();
        if let Some(mut v) = v { v.0 = Vec3::ZERO; }
        if let Some(mut w) = w { w.0 = Vec3::ZERO; }
        *t = Transform::IDENTITY;
        c.entity(e).try_despawn();
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(FixedPostUpdate, drop_broken_bodies.before(PhysicsSystems::First));
    app.add_plugins(PhysicsPlugins::default()).insert_resource(Gravity(Vec3::NEG_Y * 19.62));
    app.init_resource::<Layers>().init_resource::<Contacts>().init_resource::<Shapes>();
    let w = app.world_mut();
    let q = Queries { space: SystemState::new(w), slide: SystemState::new(w) };
    w.insert_resource(q);
    app.add_systems(PostUpdate, collect);
    // Injected input goes in after the real devices so "just pressed" lasts exactly one frame.
    app.init_resource::<FakeKeys>().add_systems(PreUpdate, fake_keys.after(bevy::input::InputSystems).before(crate::ui::Clicks));
}

/// Key changes queued by a playtest: `(name, down)`.
#[derive(Resource, Default)]
pub struct FakeKeys(pub Vec<(String, bool)>);

fn fake_keys(world: &mut World) {
    for (k, down) in std::mem::take(&mut world.resource_mut::<FakeKeys>().0) {
        if let Err(e) = press(world, &k, down) {
            crate::logs::push("error", e);
        }
    }
}

pub fn reset(world: &mut World) {
    world.insert_resource(Layers::default());
    world.insert_resource(Contacts::default());
    world.insert_resource(Shapes::default());
    world.resource_mut::<crate::post::Effects>().list.clear();
    crate::terrain::unload(world);
    crate::live::unload(world);
    crate::sim::unload(world);
    crate::ui::reset(world);
    crate::audio::silence(world);
    world.insert_resource(crate::nav::Navs::default());
    world.insert_resource(crate::fx::Cache::default());
    world.insert_resource(Gravity(Vec3::NEG_Y * 19.62));
}

fn collect(mut start: MessageReader<CollisionStart>, mut end: MessageReader<CollisionEnd>, sensors: Query<(), With<Sensor>>, vel: Query<&LinearVelocity>, mut out: ResMut<Contacts>) {
    let v = |e: Entity| vel.get(e).map_or(Vec3::ZERO, |v| v.0);
    for c in start.read() {
        let s = sensors.contains(c.collider1) || sensors.contains(c.collider2);
        out.0.push((c.body1.unwrap_or(c.collider1), c.body2.unwrap_or(c.collider2), true, s, (v(c.collider1) - v(c.collider2)).length()));
    }
    for c in end.read() {
        let s = sensors.contains(c.collider1) || sensors.contains(c.collider2);
        out.0.push((c.body1.unwrap_or(c.collider1), c.body2.unwrap_or(c.collider2), false, s, 0.0));
    }
}

pub fn take_contacts(world: &mut World) -> Vec<(Entity, Entity, bool, bool, f32)> {
    std::mem::take(&mut world.resource_mut::<Contacts>().0)
}

pub fn id(e: Entity) -> f64 {
    e.to_bits() as f64
}
pub fn ent(world: &World, v: f64) -> LuaResult<Entity> {
    match Entity::try_from_bits(v as u64) {
        Some(e) if world.get_entity(e).is_ok() => Ok(e),
        _ => err("this entity no longer exists"),
    }
}

/// Position, rotation and scale in world space without waiting for the frame's propagation pass.
pub fn world_tf(world: &World, mut e: Entity) -> bevy::math::Affine3A {
    let mut m = world.get::<Transform>(e).map_or(bevy::math::Affine3A::IDENTITY, |t| t.compute_affine());
    while let Some(p) = world.get::<ChildOf>(e) {
        e = p.parent();
        m = world.get::<Transform>(e).map_or(bevy::math::Affine3A::IDENTITY, |t| t.compute_affine()) * m;
    }
    m
}

// ---------------------------------------------------------------- visuals

/// Adds a model's meshes under `root`. Returns nothing; nodes become named child entities.
pub fn attach_model(world: &mut World, lua: &Lua, root: Entity, id: &str, m: &Arc<assets::Model>, swap: Option<&LuaValue>, shadows: bool, cull: Option<f32>) -> LuaResult<()> {
    let slots: Vec<String> = m.nodes.iter().flat_map(|n| &n.parts).map(|p| p.mat.clone()).collect();
    let swap = assets::swap(world, swap, &slots)?;
    let old: Vec<Entity> = world.get::<Children>(root).map(|c| c.iter().filter(|e| world.get::<Visual>(*e).is_some()).collect()).unwrap_or_default();
    old.into_iter().for_each(|e| { world.despawn(e); });
    world.entity_mut(root).remove::<(Mesh3d, MeshMaterial3d<SolidMat>, MeshMaterial3d<WarpMat>, SkinnedMesh, VisibilityRange, Animator)>();
    let scale = world.get::<Transform>(root).map_or(1.0, |t| t.scale.max_element());
    let resolve = |world: &mut World, slot: &str| -> LuaResult<(Mat, String)> {
        let id = swap.of(slot);
        Ok((assets::material(world, lua, &id)?, id))
    };
    // Joints first, so skinned parts can refer to them.
    let mut skin = None;
    if let Some(sk) = &m.skeleton {
        let mut joints: Vec<Entity> = Vec::new();
        for i in 0..sk.names.len() {
            let parent = sk.parents[i].map_or(root, |p| joints[p]);
            joints.push(world.spawn((sk.rest[i], Visibility::default(), Name::new(sk.names[i].clone()), Visual, ChildOf(parent))).id());
        }
        let key = Arc::as_ptr(sk) as usize;
        let bind = match world.resource::<Clips>().binds.get(&key) { Some(h) => h.clone(), None => {
            let h = world.resource_mut::<Assets<SkinnedMeshInverseBindposes>>().add(SkinnedMeshInverseBindposes::from(sk.inverse_bind.clone()));
            world.resource_mut::<Clips>().binds.insert(key, h.clone());
            h
        } };
        world.entity_mut(root).insert(Animator::new(sk.clone(), joints.clone()));
        skin = Some(SkinnedMesh { inverse_bindposes: bind, joints });
    }
    let cull = cull.unwrap_or(m.cull) * scale;
    let simple = m.nodes.len() == 1 && m.nodes[0].parts.len() == 1 && m.ranges.is_empty() && skin.is_none() && cull <= 0.0;
    let mut ents: Vec<Entity> = Vec::new();
    for (i, n) in m.nodes.iter().enumerate() {
        let e = if i == 0 && n.tf == Transform::IDENTITY { root } else {
            world.spawn((n.tf, Visibility::default(), Name::new(n.name.clone()), Visual, ChildOf(n.parent.map_or(root, |p| ents[p])))).id()
        };
        ents.push(e);
        for p in &n.parts {
            let (mat, shown) = resolve(world, &p.mat)?;
            for (l, mesh) in p.lods.iter().enumerate() {
                let mut x = if simple { world.entity_mut(e) } else { world.spawn((Transform::IDENTITY, Visual, ChildOf(e))) };
                x.insert((Mesh3d(mesh.clone()), Slot(p.mat.clone()), Shown(shown.clone())));
                mat.insert(&mut x);
                if let Some(r) = range(&m.ranges, l, cull, scale) { x.insert(r); }
                if !shadows || !m.shadows { x.insert(NotShadowCaster); }
                if let Some(s) = &skin { x.insert((s.clone(), bevy::camera::visibility::DynamicSkinnedMeshBounds)); }
            }
        }
    }
    world.entity_mut(root).insert(ModelRef { id: id.into(), model: m.clone() });
    Ok(())
}

/// Dithered cross-fade window for one LOD.
pub fn range(ranges: &[f32], l: usize, cull: f32, scale: f32) -> Option<VisibilityRange> {
    if ranges.is_empty() && cull <= 0.0 {
        return None;
    }
    let fade = |d: f32| d * 0.9..d;
    let start = if l == 0 { 0.0..0.0 } else { fade(ranges[l - 1] * scale) };
    let end = if l < ranges.len() { fade(ranges[l] * scale) } else if cull > 0.0 { fade(cull.max(start.end * 1.05)) } else { 1e9..1e9 };
    Some(VisibilityRange { start_margin: start, end_margin: end, use_aabb: false })
}

#[derive(Component)]
pub struct Visual;
/// The material currently on a part, when it differs from the authored one.
#[derive(Component)]
pub struct Shown(pub String);
/// The material name a mesh part was authored with.
#[derive(Component)]
pub struct Slot(pub String);

fn parts(world: &World, root: Entity) -> Vec<Entity> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(e) = stack.pop() {
        if world.get::<Mesh3d>(e).is_some() {
            out.push(e);
        }
        if let Some(c) = world.get::<Children>(e) {
            stack.extend(c.iter().filter(|c| world.get::<Visual>(*c).is_some()));
        }
    }
    out
}

/// The model's materials by name, what stands in for each, and colour and glow where they were changed
/// on this entity alone.
pub fn shown(world: &World, root: Entity) -> Vec<(String, String, Option<(Vec3, Vec3)>)> {
    let own = world.get::<Unique>(root).is_some();
    let mut v: Vec<(String, String, Option<(Vec3, Vec3)>)> = Vec::new();
    for p in parts(world, root) {
        let (Some(a), Some(b)) = (world.get::<Slot>(p), world.get::<Shown>(p)) else { continue };
        if v.iter().any(|x| x.0 == a.0) { continue; }
        let q = if own { mat_of(world, p).and_then(|m| mat::params(world, &m)).map(|q| (q.base.truncate(), q.emissive.truncate())) } else { None };
        v.push((a.0.clone(), b.0.clone(), q));
    }
    v
}

/// The connection to other players. It outlives scenes, so a game can change level together.
#[derive(Resource)]
pub struct Online(pub crate::net::Net);

/// Players can only meet in the same version of the same game.
fn game_key(w: &World) -> u64 {
    let g = w.resource::<super::Game>();
    let src = std::fs::read_to_string(g.dir.join("game.luau")).unwrap_or_default();
    crate::gpu::hash((&g.name, src, env!("CARGO_PKG_VERSION")))
}

fn mat_of(world: &World, e: Entity) -> Option<Mat> {
    world.get::<MeshMaterial3d<SolidMat>>(e).map(|m| Mat::Solid(m.0.clone())).or_else(|| world.get::<MeshMaterial3d<WarpMat>>(e).map(|m| Mat::Warp(m.0.clone())))
}

/// Gives an entity its own copy of its materials so it can change without affecting others.
fn make_unique(world: &mut World, root: Entity) {
    if world.get::<Unique>(root).is_some() {
        return;
    }
    let mut copies: Vec<(Mat, Mat)> = Vec::new();
    for e in parts(world, root) {
        let Some(m) = mat_of(world, e) else { continue };
        let c = match copies.iter().find(|c| c.0 == m) {
            Some(c) => c.1.clone(),
            None => {
                let n = match &m {
                    Mat::Solid(h) => { let mut a = world.resource_mut::<Assets<SolidMat>>(); let c = a.get(h).cloned(); Mat::Solid(c.map_or(h.clone(), |c| a.add(c))) }
                    Mat::Warp(h) => { let mut a = world.resource_mut::<Assets<WarpMat>>(); let c = a.get(h).cloned(); Mat::Warp(c.map_or(h.clone(), |c| a.add(c))) }
                };
                copies.push((m, n.clone()));
                n
            }
        };
        c.insert(&mut world.entity_mut(e));
    }
    world.entity_mut(root).insert(Unique);
}

// ---------------------------------------------------------------- physics

fn mesh_collider(g: &Geo) -> Option<Collider> {
    let idx: Vec<[u32; 3]> = g.idx.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
    Collider::try_trimesh_with_config(g.pos.clone(), idx, TrimeshFlags::FIX_INTERNAL_EDGES).ok()
}

/// One convex hull per loose piece, which suits most assembled props.
fn hulls(g: &Geo) -> Option<Collider> {
    let mut v: Vec<(Vec3, Quat, Collider)> = Vec::new();
    let parts = g.split_loose();
    if parts.len() > 48 {
        return Collider::convex_hull(&g.pos);
    }
    for p in parts {
        if let Some(c) = Collider::convex_hull(&p.pos) { v.push((Vec3::ZERO, Quat::IDENTITY, c)); }
    }
    match v.len() { 0 => None, 1 => v.pop().map(|c| c.2), _ => Some(Collider::compound(v)) }
}

fn shape(world: &mut World, what: &str, v: Option<LuaValue>, dynamic: bool, model: Option<(String, Arc<assets::Model>)>) -> LuaResult<Collider> {
    let need = |k: &str| LuaError::runtime(format!("{what}: shape \"{k}\" needs a model to fit; give sizes instead, e.g. shape = {{box = vec3(1, 2, 1)}}"));
    let mut kind = match &v {
        Some(LuaValue::Table(t)) => {
            let o = Opts::new(Some(t.clone()), format!("{what} shape"));
            let at = o.v3("at", Vec3::ZERO)?;
            let rot = o.get::<Rot>("rot")?.map_or(Quat::IDENTITY, |r| r.0);
            let r = o.f("radius", 0.5)?;
            let h = o.f("height", 1.0)?;
            let c = if let Some(b) = o.get::<V3>("box")? { Collider::cuboid(b.0.x, b.0.y, b.0.z) } else {
                match o.s("type")?.as_deref() {
                    Some("sphere") => Collider::sphere(r),
                    Some("cylinder") => Collider::cylinder(r, h),
                    // Height is the total height, ends included.
                    None | Some("capsule") => Collider::capsule(r, (h - 2.0 * r).max(0.01)),
                    Some("ground") => Collider::half_space(Vec3::Y),
                    Some(k) => return err(unknown(&format!("{what} shape type"), k, ["sphere", "cylinder", "capsule", "ground"].into_iter())),
                }
            };
            o.finish()?;
            return Ok(if at == Vec3::ZERO && rot == Quat::IDENTITY { c } else { Collider::compound(vec![(at, rot, c)]) });
        }
        Some(LuaValue::String(s)) => s.to_string_lossy(),
        None => "auto".into(),
        Some(v) => return err(format!("{what}: `shape` must be a name or a table, got {}", describe(v))),
    };
    let Some((id, m)) = model else { return Err(need(&kind)) };
    if kind == "auto" {
        kind = m.shape.clone().unwrap_or(if dynamic { "hulls".into() } else { "mesh".into() });
    }
    if dynamic && kind == "mesh" {
        return err(format!("{what}: a moving body cannot use shape \"mesh\"; use \"hulls\", \"hull\", \"box\" or explicit sizes"));
    }
    let key = format!("{id}|{kind}");
    if let Some(c) = world.resource::<Shapes>().0.get(&key) {
        return Ok(c.clone());
    }
    let (size, mid) = ((m.max - m.min).max(Vec3::splat(0.001)), (m.max + m.min) * 0.5);
    let at = |c: Collider| Collider::compound(vec![(mid, Quat::IDENTITY, c)]);
    let r = (size.x.max(size.z) * 0.5).max(0.001);
    let c = match kind.as_str() {
        "box" => Some(at(Collider::cuboid(size.x, size.y, size.z))),
        "sphere" => Some(at(Collider::sphere(size.max_element() * 0.5))),
        "capsule" => Some(at(Collider::capsule(r.min(size.y * 0.5), (size.y - 2.0 * r).max(0.001)))),
        "cylinder" => Some(at(Collider::cylinder(r, size.y))),
        "trunk" => {
            // Fits the lowest part only, so nobody bumps into leaves.
            let low: Vec<f32> = m.geo.pos.iter().filter(|p| p.y > size.y * 0.02 && p.y < (size.y * 0.16).max(0.3)).map(|p| vec2(p.x, p.z).length()).collect();
            let r = if low.is_empty() { r * 0.1 } else { let mut l = low; l.sort_by(f32::total_cmp); l[l.len() / 3].clamp(0.05, r) };
            Some(Collider::compound(vec![(Vec3::Y * size.y * 0.35, Quat::IDENTITY, Collider::cylinder(r, size.y * 0.7))]))
        }
        "hull" => Collider::convex_hull(&m.geo.pos),
        "hulls" => hulls(&m.geo),
        // Full detail is wasted on collision; a light simplification keeps contacts fast.
        "mesh" => mesh_collider(&if m.geo.tri_count() > 3000 { m.geo.simplify(0.4, 0.01, false) } else { (*m.geo).clone() }),
        k => return err(unknown(&format!("{what} shape"), k, ["auto", "box", "sphere", "capsule", "cylinder", "trunk", "hull", "hulls", "mesh"].into_iter())),
    }.ok_or_else(|| LuaError::runtime(format!("{what}: could not build a \"{kind}\" collider from this model")))?;
    world.resource_mut::<Shapes>().0.insert(key, c.clone());
    Ok(c)
}

/// Static collider for scattered models: the model's own `shape`, or its mesh.
pub fn model_collider(w: &mut World, id: &str, m: &Arc<assets::Model>) -> Result<Collider, String> {
    shape(w, id, None, false, Some((id.into(), m.clone()))).map_err(|e| plain(&e))
}

fn mask(world: &mut World, v: Option<LuaValue>) -> LuaResult<u32> {
    let mut l = world.resource_mut::<Layers>();
    match v {
        None => Ok(u32::MAX),
        Some(LuaValue::String(s)) => l.bit(&s.to_string_lossy()),
        Some(LuaValue::Table(t)) => { let mut m = 0; for s in t.sequence_values::<String>() { m |= l.bit(&s?)?; } Ok(m) }
        Some(v) => err(format!("a layer mask is a name or list of names, got {}", describe(&v))),
    }
}

fn set_body(world: &mut World, e: Entity, t: LuaTable) -> LuaResult<()> {
    let o = Opts::new(Some(t), "body");
    let kind = o.s("type")?.unwrap_or("static".into());
    let model = world.get::<ModelRef>(e).map(|m| (m.id.clone(), m.model.clone()));
    let body = match kind.as_str() {
        "static" => RigidBody::Static,
        "dynamic" => RigidBody::Dynamic,
        "kinematic" | "character" => RigidBody::Kinematic,
        "sensor" => RigidBody::Static,
        k => return err(unknown("body type", k, ["static", "dynamic", "kinematic", "character", "sensor"].into_iter())),
    };
    let moving = kind != "static";
    let mut sh = o.get::<LuaValue>("shape")?;
    if kind == "character" && sh.is_none() && model.as_ref().is_none_or(|m| m.1.shape.is_none()) && model.is_none() {
        sh = Some(LuaValue::Table({ let t = o.table().unwrap().weak_lua().upgrade().create_table()?; t.set("radius", 0.35)?; t.set("height", 1.8)?; t.set("at", V3(vec3(0.0, 0.9, 0.0)))?; t }));
    } else if kind == "character" && sh.is_none() {
        sh = Some(LuaValue::String(o.table().unwrap().weak_lua().upgrade().create_string("capsule")?));
    }
    let collider = shape(world, "body", sh, moving, model)?;
    let layer = { let n = o.s("layer")?.unwrap_or("default".into()); world.resource_mut::<Layers>().bit(&n)? };
    let filter = { let m = o.get("mask")?; mask(world, m)? };
    let mut w = world.entity_mut(e);
    w.insert((body, collider, CollisionLayers::from_bits(layer, filter), CollisionEventsEnabled, Friction::new(o.f("friction", 0.6)?), Restitution::new(o.f("bounce", 0.0)?), GravityScale(o.f("gravity", 1.0)?), LinearDamping(o.f("damping", 0.02)?), AngularDamping(o.f("spinDamping", 0.05)?), TransformInterpolation));
    if kind == "sensor" { w.insert(Sensor); } else { w.remove::<Sensor>(); }
    if let Some(m) = o.get::<f32>("mass")? { w.insert(Mass(m.max(1e-4))); }
    if let Some(m) = o.get::<V3>("centerOfMass")? { w.insert((CenterOfMass(m.0), NoAutoCenterOfMass)); }
    if o.flag("ccd", false)? { w.insert(SweptCcd::default()); }
    if let Some(l) = o.s("lock")? {
        let mut a = LockedAxes::new();
        for k in l.split_whitespace() {
            a = match k { "x" => a.lock_translation_x(), "y" => a.lock_translation_y(), "z" => a.lock_translation_z(), "rx" => a.lock_rotation_x(), "ry" => a.lock_rotation_y(), "rz" => a.lock_rotation_z(), "rot" => a.lock_rotation_x().lock_rotation_y().lock_rotation_z(), k => return err(unknown("body lock", k, ["x", "y", "z", "rx", "ry", "rz", "rot"].into_iter())) };
        }
        w.insert(a);
    }
    if kind == "character" { w.insert(Walker::default()); }
    o.finish()
}

/// Moves a character for one step: gravity, slopes, steps and sliding along walls.
fn walk(world: &mut World, e: Entity, vel: Vec3, dt: f32, o: &Opts) -> LuaResult<(bool, Vec3, f32)> {
    let (jump, gravity, step, slope) = (o.get::<f32>("jump")?, o.f("gravity", 1.0)?, o.f("step", 0.4)?, o.f("slope", 50.0)?.to_radians().cos());
    let fly = o.flag("fly", false)?;
    o.finish()?;
    let Some(col) = world.get::<Collider>(e).cloned() else { return err("walk needs `body = \"character\"`") };
    let layers = world.get::<CollisionLayers>(e).copied().unwrap_or_default();
    let g = world.resource::<Gravity>().0.y * gravity;
    let t = *world.get::<Transform>(e).unwrap();
    let Some(mut st) = world.get_mut::<Walker>(e).map(|mut w| std::mem::take(&mut *w)) else { return err("walk needs `body = \"character\"`") };
    let sensors: Vec<Entity> = world.query_filtered::<Entity, With<Sensor>>().iter(world).collect();
    world.resource_scope(|world, mut q: Mut<Queries>| -> LuaResult<()> {
        let ms = q.slide.get(world).map_err(LuaError::external)?;
        let mut f = SpatialQueryFilter::from_mask(layers.filters);
        f.excluded_entities.insert(e);
        f.excluded_entities.extend(sensors);
        let cfg = MoveAndSlideConfig::default();
        let mut p = t.translation;
        let slide = |p: Vec3, v: Vec3| {
            let mut hit = false;
            let r = ms.move_and_slide(&col, p, t.rotation, v, Duration::from_secs_f32(dt), &cfg, &f, |h| { hit |= h.normal.y.abs() < slope; MoveAndSlideHitResponse::Accept });
            (r.position, r.projected_velocity, hit)
        };
        let floor = |p: Vec3, d: f32| ms.cast_move(&col, p, t.rotation, Vec3::NEG_Y * d, 0.01, &f).filter(|h| h.normal1.y > slope);
        if fly {
            p = slide(p, vel).0;
            st.grounded = false;
        } else {
            if st.grounded && st.vy <= 0.0 { st.vy = 0.0; }
            if let Some(j) = jump { st.vy = j; st.grounded = false; }
            if !st.grounded { st.vy += g * dt; }
            let was = st.grounded;
            // Follow the slope while walking so speed stays even.
            let flat = vec3(vel.x, 0.0, vel.z);
            let along = if was && st.ground != Vec3::ZERO { let s = flat.length(); (flat - st.ground * flat.dot(st.ground)).normalize_or_zero() * s } else { flat };
            let (np, _, blocked) = slide(p, along);
            let mut best = np;
            if blocked && was && step > 0.0 && flat != Vec3::ZERO {
                // Try again from a step higher, then settle back down.
                let up = ms.cast_move(&col, p, t.rotation, Vec3::Y * step, 0.01, &f).map_or(step, |h| h.distance);
                let (hp, ..) = slide(p + Vec3::Y * up, flat);
                if let Some(h) = floor(hp, up + 0.05) {
                    let q = hp - Vec3::Y * h.distance;
                    if (q - p).with_y(0.0).length() > (np - p).with_y(0.0).length() + 1e-3 { best = q; }
                }
            }
            p = best;
            if st.vy != 0.0 {
                let v = vec3(0.0, st.vy, 0.0);
                let (np, pv, _) = slide(p, v);
                if st.vy > 0.0 && pv.y < st.vy * 0.5 { st.vy = 0.0; }
                p = np;
            }
            let reach = if was && st.vy <= 0.0 { step * 0.75 + 0.05 } else { 0.06 };
            match floor(p, reach).filter(|_| st.vy <= 0.0) {
                Some(h) => { p.y -= h.distance; st.grounded = true; st.ground = h.normal1; }
                None => { st.grounded = false; st.ground = Vec3::ZERO; }
            }
            st.air = if st.grounded { 0.0 } else { st.air + dt };
        }
        world.get_mut::<Transform>(e).unwrap().translation = p;
        Ok(())
    })?;
    let r = (st.grounded, st.ground, st.vy);
    *world.get_mut::<Walker>(e).unwrap() = st;
    Ok(r)
}

// ---------------------------------------------------------------- environment

pub fn set_env(world: &mut World, t: LuaTable) -> LuaResult<()> {
    let mut e = world.resource::<EnvState>().env.clone();
    let o = Opts::new(Some(t), "env");
    match o.get::<LuaValue>("sky")? {
        None => {}
        Some(LuaValue::String(s)) if s.to_string_lossy().starts_with("files/") => {
            let path = s.to_string_lossy();
            let image = assets::raw_image(world, &path)?;
            // The sun belongs where the picture shows it, unless the scene says otherwise.
            if let (None, None) = (o.get::<f32>("sunElevation")?, o.get::<f32>("sunAzimuth")?) && let Some((az, el)) = crate::tex::brightest(&image) { (e.sun_azimuth, e.sun_elevation) = (az + o.f("skyTurn", 0.0)?, el); }
            e.photo = Some(env::Photo { path, image, turn: 0.0, bright: 1.0 });
            e.sky = SkyKind::Painted;
        }
        Some(LuaValue::String(s)) if s == "atmosphere" => e.sky = SkyKind::Atmosphere,
        Some(LuaValue::String(s)) if s == "painted" => (e.sky, e.photo) = (SkyKind::Painted, None),
        Some(v) => e.sky = SkyKind::Color(Col::from_lua(v, &o.table().unwrap().weak_lua().upgrade()).map_err(|_| LuaError::runtime("env: `sky` is \"atmosphere\", \"painted\", a colour or a picture such as \"files/sky.hdr\""))?.0.truncate()),
    }
    let (turn, bright) = (o.get::<f32>("skyTurn")?, o.get::<f32>("skyBright")?);
    if let Some(p) = &mut e.photo { if let Some(t) = turn { p.turn = t; } if let Some(b) = bright { p.bright = b.max(0.0); } }
    macro_rules! num { ($($k:literal => $f:ident),*) => { $( if let Some(v) = o.get::<f32>($k)? { e.$f = v; } )* }; }
    macro_rules! col { ($($k:literal => $f:ident),*) => { $( if let Some(v) = o.get::<Col>($k)? { e.$f = v.0.truncate(); } )* }; }
    num!("overcast" => overcast, "storm" => storm, "flash" => flash, "wet" => wet, "snow" => snow, "rain" => rain, "clouds" => cloud_cover, "cloudScale" => cloud_scale, "stars" => stars, "sunElevation" => sun_elevation, "sunAzimuth" => sun_azimuth, "sun" => sun_intensity, "sunSoftness" => sun_soft, "shadowDistance" => shadow_distance,
        "ambient" => ambient, "ambientFlat" => ambient_flat, "fog" => fog_density, "fogSun" => fog_sun, "volumetric" => volumetric, "exposure" => exposure, "contrast" => contrast, "saturation" => saturation, "temperature" => temperature, "tint" => tint,
        "bloom" => bloom, "bloomThreshold" => bloom_threshold, "ao" => ao, "aoRadius" => ao_radius, "motionBlur" => motion_blur, "vignette" => vignette, "chroma" => chroma, "distortion" => distortion, "sharpen" => sharpen, "grain" => grain);
    col!("top" => top, "horizon" => horizon, "ground" => ground, "cloudColor" => cloud_color, "sunColor" => sun_color, "ambientColor" => ambient_color, "lift" => lift, "gain" => gain);
    if let Some(v) = o.get::<V2>("cloudOffset")? { e.cloud_offset = v.0; }
    if let Some(v) = o.get::<Col>("fogColor")? { e.fog_color = Some(v.0.truncate()); }
    if let Some(v) = o.get::<bool>("shadows")? { e.sun_shadows = v; }
    if let Some(v) = o.get::<bool>("reflections")? { e.ssr = v; }
    if let Some(v) = o.get::<bool>("contactShadows")? { e.contact_shadows = v; }
    if let Some(v) = o.get::<bool>("gi")? { e.gi = v; }
    e.gi_cell = o.f("giCell", e.gi_cell)?.clamp(0.25, 8.0);
    e.gi_boost = o.f("giBoost", e.gi_boost)?.max(0.0);
    e.shadow_cascades = o.u("cascades", e.shadow_cascades)?;
    e.shadow_size = o.u("shadowSize", e.shadow_size)?;
    e.sky_size = o.u("skySize", e.sky_size)?;
    e.volumetric_steps = o.u("volumetricSteps", e.volumetric_steps)?;
    if let Some(v) = o.s("skyCode")? { e.sky_code = v; }
    if let Some(v) = o.s("skyFunctions")? { e.sky_functions = v; }
    if let Some(u) = o.get::<LuaTable>("skyUniforms")? { e.sky_uniforms = uniforms(Some(u), "env skyUniforms", 16)?; }
    match o.get::<LuaValue>("autoExposure")? {
        None => {}
        Some(LuaValue::Boolean(b)) => e.auto_exposure = b.then_some((-2.0, 3.0, 2.0)),
        Some(LuaValue::Table(t)) => { let a = Opts::new(Some(t), "env autoExposure"); e.auto_exposure = Some((a.f("min", -2.0)?, a.f("max", 3.0)?, a.f("speed", 2.0)?)); a.finish()?; }
        Some(v) => return err(format!("env: autoExposure is true, false or {{min=, max=, speed=}}, got {}", describe(&v))),
    }
    match o.get::<LuaValue>("dof")? {
        None => {}
        Some(LuaValue::Boolean(false)) => e.dof = None,
        Some(LuaValue::Table(t)) => { let a = Opts::new(Some(t), "env dof"); e.dof = Some((a.f("focus", 10.0)?, a.f("aperture", 2.0)?)); a.finish()?; }
        Some(v) => return err(format!("env: dof is false or {{focus=metres, aperture=f-stop}}, got {}", describe(&v))),
    }
    if let Some(s) = o.s("tonemap")? {
        e.tonemap = match s.as_str() { "none" => Tonemapping::None, "agx" => Tonemapping::AgX, "aces" => Tonemapping::AcesFitted, "filmic" => Tonemapping::BlenderFilmic, "tony" => Tonemapping::TonyMcMapface, "reinhard" => Tonemapping::ReinhardLuminance, "neutral" => Tonemapping::SomewhatBoringDisplayTransform, k => return err(unknown("env tonemap", k, ["none", "agx", "aces", "filmic", "tony", "reinhard", "neutral"].into_iter())) };
    }
    if let Some(s) = o.s("aa")? {
        e.aa = match s.as_str() { "none" => Aa::None, "fxaa" => Aa::Fxaa, "smaa" => Aa::Smaa, "taa" => Aa::Taa, "msaa" => Aa::Msaa, k => return err(unknown("env aa", k, ["none", "fxaa", "smaa", "taa", "msaa"].into_iter())) };
    }
    o.finish()?;
    let mut s = world.resource_mut::<EnvState>();
    s.env = e;
    s.dirty = true;
    Ok(())
}

// ---------------------------------------------------------------- input

fn key(n: &str) -> Option<KeyCode> {
    use KeyCode::*;
    Some(match n {
        "Space" => Space, "Shift" => ShiftLeft, "RShift" => ShiftRight, "Ctrl" => ControlLeft, "Alt" => AltLeft, "Tab" => Tab, "Enter" => Enter, "Escape" => Escape, "Backspace" => Backspace, "Delete" => Delete,
        "Up" => ArrowUp, "Down" => ArrowDown, "Left" => ArrowLeft, "Right" => ArrowRight, "Minus" => Minus, "Equals" => Equal, "Comma" => Comma, "Period" => Period, "Slash" => Slash, "Backquote" => Backquote,
        "A" => KeyA, "B" => KeyB, "C" => KeyC, "D" => KeyD, "E" => KeyE, "F" => KeyF, "G" => KeyG, "H" => KeyH, "I" => KeyI, "J" => KeyJ, "K" => KeyK, "L" => KeyL, "M" => KeyM, "N" => KeyN, "O" => KeyO, "P" => KeyP, "Q" => KeyQ, "R" => KeyR, "S" => KeyS, "T" => KeyT, "U" => KeyU, "V" => KeyV, "W" => KeyW, "X" => KeyX, "Y" => KeyY, "Z" => KeyZ,
        "0" => Digit0, "1" => Digit1, "2" => Digit2, "3" => Digit3, "4" => Digit4, "5" => Digit5, "6" => Digit6, "7" => Digit7, "8" => Digit8, "9" => Digit9,
        "F1" => F1, "F2" => F2, "F3" => F3, "F4" => F4, "F5" => F5, "F6" => F6, "F7" => F7, "F8" => F8, "F9" => F9, "F10" => F10, "F11" => F11, "F12" => F12,
        "LBracket" => BracketLeft, "RBracket" => BracketRight, "Semicolon" => Semicolon,
        _ => return None,
    })
}
const KEYS: [&str; 71] = ["Space", "Shift", "RShift", "Ctrl", "Alt", "Tab", "Enter", "Escape", "Backspace", "Delete", "Up", "Down", "Left", "Right", "Minus", "Equals", "Comma", "Period", "Slash", "Backquote", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "LBracket", "RBracket", "Semicolon"];
const MOUSE: [&str; 5] = ["Mouse1", "Mouse2", "Mouse3", "Mouse4", "Mouse5"];
const PADS: [&str; 16] = ["PadA", "PadB", "PadX", "PadY", "PadLB", "PadRB", "PadLT", "PadRT", "PadStart", "PadSelect", "PadUp", "PadDown", "PadLeft", "PadRight", "PadL3", "PadR3"];

pub fn known_key(n: &str) -> bool {
    key(n).is_some() || button(n).is_some()
}
fn button(n: &str) -> Option<MouseButton> {
    Some(match n { "Mouse1" => MouseButton::Left, "Mouse2" => MouseButton::Right, "Mouse3" => MouseButton::Middle, "Mouse4" => MouseButton::Back, "Mouse5" => MouseButton::Forward, _ => return None })
}
fn pad(n: &str) -> Option<GamepadButton> {
    use GamepadButton::*;
    Some(match n { "PadA" => South, "PadB" => East, "PadX" => West, "PadY" => North, "PadLB" => LeftTrigger, "PadRB" => RightTrigger, "PadLT" => LeftTrigger2, "PadRT" => RightTrigger2, "PadStart" => Start, "PadSelect" => Select, "PadUp" => DPadUp, "PadDown" => DPadDown, "PadLeft" => DPadLeft, "PadRight" => DPadRight, "PadL3" => LeftThumb, "PadR3" => RightThumb, _ => return None })
}

/// Presses or releases a control as if a player did, for playtests.
fn press(world: &mut World, n: &str, down: bool) -> Result<(), String> {
    if let Some(k) = key(n) {
        let mut i = world.resource_mut::<ButtonInput<KeyCode>>();
        if down { i.press(k) } else { i.release(k) }
    } else if let Some(b) = button(n) {
        let mut i = world.resource_mut::<ButtonInput<MouseButton>>();
        if down { i.press(b) } else { i.release(b) }
    } else {
        return Err(format!("unknown key \"{n}\". Use letters (\"W\"), digits, \"Space\", \"Shift\", \"Ctrl\", \"Up\", \"Mouse1\", \"Mouse2\", ..."));
    }
    Ok(())
}

/// Mouse movement injected by a playtest for the next frame.
#[derive(Resource, Default)]
pub struct FakeMouse {
    pub delta: Vec2,
    pub cursor: Option<Vec2>,
    pub wheel: f32,
}

// ---------------------------------------------------------------- bindings

pub fn register(lua: &Lua) -> LuaResult<()> {
    let g = lua.globals();
    let e = lua.create_table()?;
    macro_rules! f { ($n:literal, $c:expr) => { e.set($n, lua.create_function($c)?)?; }; }
    g.set("vec3", g.get::<LuaTable>("vector")?.get::<LuaFunction>("create")?)?;
    g.set("quat", lua.create_function(|_, r: Rot| Ok(Q(r.0)))?)?;
    g.set("lookRotation", lua.create_function(|_, (d, up): (V3, Option<V3>)| Ok(Q(Transform::IDENTITY.looking_to(d.0.normalize_or(Vec3::NEG_Z), up.map_or(Vec3::Y, |u| u.0)).rotation)))?)?;
    g.set("rgb", lua.create_function(|_, (r, g, b): (f32, f32, f32)| { let c = bevy::color::LinearRgba::from(bevy::color::Srgba::new(r, g, b, 1.0)); Ok(V3(vec3(c.red, c.green, c.blue))) })?)?;
    g.set("color", lua.create_function(|_, c: Col| Ok(V3(c.0.truncate())))?)?;
    f!("nextScene", |lua, n: Option<String>| lua.set_named_registry_value("next scene", n));
    f!("warmSound", |_, n: String| with(|w| crate::audio::clip(w, &n).map(|_| ())));
    f!("setStart", |lua, f: LuaFunction| lua.set_named_registry_value("start", f));
    f!("setVectorMethods", |lua, t: LuaTable| { let m = lua.create_table()?; m.set("__index", t)?; lua.set_type_metatable::<mlua::Vector>(Some(m)); Ok(()) });
    f!("load", |_, (kind, id): (String, String)| with(|w| super::load_value(w, &kind, &id)));
    f!("edits", |_, (kind, id): (String, String)| with(|w| { let f = format!("{id}.edits"); if w.resource::<super::Game>().dir.join(&kind).join(format!("{f}.luau")).is_file() { super::load_value(w, &kind, &f) } else { Ok(LuaNil) } }));
    f!("exists", |_, (kind, id): (String, String)| with(|w| Ok(super::list(w, &kind).contains(&id))));
    f!("list", |_, kind: String| with(|w| Ok(super::list(w, &kind))));
    f!("log", |_, (level, m): (String, String)| { crate::logs::push(if level == "error" { "error" } else if level == "warn" { "warn" } else { "print" }, m); Ok(()) });
    f!("unknown", |_, (what, k, valid): (String, String, Vec<String>)| Ok(unknown(&what, &k, valid.iter().map(|s| s.as_str()))));
    f!("errorText", |_, e: LuaValue| Ok(match e { LuaValue::Error(e) => plain(&e), v => super::show(&v, 0) }));

    // Entities
    f!("spawn", |_, (name, parent, pos, rot, scale): (Option<String>, Option<f64>, V3, Rot, V3)| with(|w| {
        let p = match parent { Some(p) => Some(ent(w, p)?), None => None };
        let mut e = w.spawn((Owned, Transform { translation: pos.0, rotation: rot.0, scale: scale.0 }, Visibility::default()));
        if let Some(n) = name { e.insert(Name::new(n)); }
        if let Some(p) = p { e.insert(ChildOf(p)); }
        Ok(id(e.id()))
    }));
    f!("despawn", |_, i: f64| with(|w| { if let Ok(e) = ent(w, i) { w.despawn(e); } Ok(()) }));
    f!("alive", |_, i: f64| with(|w| Ok(ent(w, i).is_ok())));
    f!("clear", |_, ()| with(|w| {
        crate::terrain::unload(w);
        crate::ui::reset(w);
        w.insert_resource(crate::nav::Navs::default());
        let old: Vec<Entity> = w.query_filtered::<Entity, (With<Owned>, Without<ChildOf>)>().iter(w).collect();
        old.into_iter().for_each(|e| { w.despawn(e); });
        w.resource_mut::<Contacts>().0.clear();
        Ok(())
    }));
    macro_rules! tf { ($n:literal, |$t:ident| $e:expr) => { f!($n, |_, i: f64| with(|w| { let e = ent(w, i)?; let $t = w.get::<Transform>(e).ok_or(LuaError::runtime("no transform"))?; Ok($e) })); }; }
    tf!("getPos", |t| V3(t.translation));
    tf!("getRot", |t| V3(to_euler(t.rotation)));
    tf!("getQuat", |t| Q(t.rotation));
    tf!("getScale", |t| V3(t.scale));
    macro_rules! set { ($n:literal, $t:ty, |$x:ident, $v:ident| $e:expr) => { f!($n, |_, (i, $v): (f64, $t)| with(|w| { let e = ent(w, i)?; if let Some(mut $x) = w.get_mut::<Transform>(e) { $e; } Ok(()) })); }; }
    set!("setPos", V3, |t, v| t.translation = v.0);
    set!("setRot", Rot, |t, v| t.rotation = v.0);
    set!("setScale", V3, |t, v| t.scale = v.0);
    f!("worldTf", |_, i: f64| with(|w| { let e = ent(w, i)?; let (_, r, t) = world_tf(w, e).to_scale_rotation_translation(); Ok((V3(t), Q(r))) }));
    f!("toWorld", |_, (i, p): (f64, V3)| with(|w| { let e = ent(w, i)?; Ok(V3(world_tf(w, e).transform_point3(p.0))) }));
    f!("toLocal", |_, (i, p): (f64, V3)| with(|w| { let e = ent(w, i)?; Ok(V3(world_tf(w, e).inverse().transform_point3(p.0))) }));
    f!("setParent", |_, (i, p, keep): (f64, Option<f64>, Option<bool>)| with(|w| {
        let e = ent(w, i)?;
        let m = world_tf(w, e);
        match p {
            Some(p) => {
                let p = ent(w, p)?;
                if keep.unwrap_or(false) { let l = world_tf(w, p).inverse() * m; w.entity_mut(e).insert(Transform::from_matrix(l.into())); }
                w.entity_mut(e).insert(ChildOf(p));
            }
            None => { w.entity_mut(e).insert(Transform::from_matrix(m.into())).remove::<ChildOf>(); }
        }
        Ok(())
    }));
    f!("setVisible", |_, (i, v): (f64, bool)| with(|w| { let e = ent(w, i)?; w.entity_mut(e).insert(if v { Visibility::Inherited } else { Visibility::Hidden }); Ok(()) }));
    f!("child", |_, (i, n): (f64, String)| with(|w| {
        let e = ent(w, i)?;
        let mut stack = vec![e];
        while let Some(x) = stack.pop() {
            if x != e && w.get::<Name>(x).is_some_and(|m| m.as_str() == n) { return Ok(Some(id(x))); }
            if let Some(c) = w.get::<Children>(x) { stack.extend(c.iter()); }
        }
        Ok(None)
    }));

    // Looks
    f!("setModel", |lua, (i, m, params, swap, shadows, cull): (f64, LuaValue, Option<LuaTable>, Option<LuaValue>, Option<bool>, Option<f32>)| with(|w| {
        let e = ent(w, i)?;
        let (name, m) = match &m {
            LuaValue::String(s) => { let s = s.to_string_lossy(); let m = assets::model(w, lua, &s, params.clone())?; (format!("{s}?{}", assets::params_key(&params)?), m) }
            LuaValue::UserData(u) if u.is::<super::geo_api::G>() => { let g = u.borrow::<super::geo_api::G>()?.0.clone(); let o = Opts::new(None, "model"); (format!("inline{}", id(e)), Arc::new(assets::finish_model(w, "inline model", vec![("root".into(), None, Transform::IDENTITY, g)], &[], &o, None, vec![])?)) }
            LuaValue::Table(t) => { let m = Arc::new(assets::build_model(w, lua, "inline model", t.clone(), params, None)?); (format!("inline{}", id(e)), m) }
            v => return err(format!("`model` must be a model name, a Geo or a definition table, got {}", describe(v))),
        };
        attach_model(w, lua, e, &name, &m, swap.as_ref(), shadows.unwrap_or(true), cull)
    }));
    f!("modelInfo", |lua, (id, params): (String, Option<LuaTable>)| with(|w| {
        let m = assets::model(w, lua, &id, params)?;
        let t = lua.create_table()?;
        t.set("min", V3(m.min))?; t.set("max", V3(m.max))?; t.set("size", V3(m.max - m.min))?; t.set("tris", m.geo.tri_count())?;
        t.set("nodes", m.nodes.iter().map(|n| n.name.clone()).collect::<Vec<_>>())?;
        t.set("lods", m.nodes.iter().flat_map(|n| &n.parts).fold(Vec::<usize>::new(), |mut a, p| { a.resize(a.len().max(p.tris.len()), 0); p.tris.iter().zip(&mut a).for_each(|(t, a)| *a += t); a }))?;
        t.set("lodDistances", m.ranges.clone())?;
        t.set("clips", m.clips.clone())?;
        if let Some(s) = &m.skeleton { t.set("bones", s.names.clone())?; }
        Ok(t)
    }));
    // The mesh an entity shows right now, with any swapped materials.
    f!("entityGeo", |_, i: f64| with(|w| {
        let e = ent(w, i)?;
        let Some(m) = w.get::<ModelRef>(e).map(|m| m.model.clone()) else { return err("this entity has no model") };
        let mut g = (*m.geo).clone();
        for p in parts(w, e) {
            if let (Some(a), Some(b)) = (w.get::<Slot>(p), w.get::<Shown>(p)) && let Some(n) = g.mats.iter_mut().find(|n| **n == a.0) { *n = b.0.clone(); }
        }
        Ok(super::geo_api::G(g))
    }));
    f!("modelGeo", |lua, (id, params): (String, Option<LuaTable>)| with(|w| Ok(super::geo_api::G((*assets::model(w, lua, &id, params)?.geo).clone()))));
    f!("setMaterial", |lua, (i, m): (f64, LuaValue)| with(|w| {
        let e = ent(w, i)?;
        let slots: Vec<String> = parts(w, e).into_iter().filter_map(|p| w.get::<Slot>(p).map(|s| s.0.clone())).collect();
        let swap = assets::swap(w, Some(&m), &slots)?;
        w.entity_mut(e).remove::<(Unique, crate::live::Lit)>();
        for p in parts(w, e) {
            let slot = w.get::<Slot>(p).map(|s| s.0.clone()).unwrap_or_default();
            let id = swap.of(&slot);
            let mat = assets::material(w, lua, &id)?;
            let mut x = w.entity_mut(p);
            x.remove::<(MeshMaterial3d<SolidMat>, MeshMaterial3d<WarpMat>)>();
            x.insert(Shown(id));
            mat.insert(&mut x);
        }
        Ok(())
    }));
    f!("setUniform", |lua, (i, name, v): (f64, String, LuaValue)| with(|w| {
        let e = ent(w, i)?;
        make_unique(w, e);
        if name == "color" || name == "emissive" { w.entity_mut(e).remove::<crate::live::Lit>(); }
        let val = uniform(&v, lua)?.0;
        let mut hit = false;
        let mut names = vec!["color".to_string(), "alpha".into(), "rough".into(), "metal".into(), "emissive".into(), "wind".into()];
        for p in parts(w, e) {
            // What it shows now, which may not be what the model was made with.
            let slot = w.get::<Shown>(p).map(|s| s.0.clone()).unwrap_or_default();
            let users: Vec<String> = w.resource::<assets::Assets_>().mat_specs.get(&slot).map(|s| s.uniforms.iter().map(|u| u.0.clone()).collect()).unwrap_or_default();
            let Some(m) = mat_of(w, p) else { continue };
            let u = users.iter().position(|n| *n == name);
            names.extend(users);
            mat::edit(w, &m, |q| {
                // Parts whose material lacks the value are left alone.
                hit |= u.is_some() || matches!(name.as_str(), "color" | "alpha" | "rough" | "metal" | "emissive" | "wind");
                match (name.as_str(), u) {
                    (_, Some(k)) => q.user[k] = val,
                    ("color", _) => q.base = val.truncate().extend(q.base.w),
                    ("alpha", _) => q.base.w = val.x,
                    ("rough", _) => q.surf.x = val.x,
                    ("metal", _) => q.surf.y = val.x,
                    ("emissive", _) => q.emissive = val.truncate().extend(q.emissive.w),
                    ("wind", _) => q.emissive.w = val.x,
                    _ => {}
                }
            });
        }
        if !hit { return err(unknown("this entity's materials", &name, names.iter().map(|s| s.as_str()))); }
        Ok(())
    }));
    f!("setTag", |_, (i, t): (f64, u32)| with(|w| { let e = ent(w, i)?; for p in parts(w, e) { let mut m = MeshTag::default(); m.value = t; w.entity_mut(p).insert(m); } Ok(()) }));
    f!("setShadow", |_, (i, cast, receive): (f64, bool, bool)| with(|w| { let e = ent(w, i)?; for p in parts(w, e) { let mut x = w.entity_mut(p); if cast { x.remove::<NotShadowCaster>(); } else { x.insert(NotShadowCaster); } if receive { x.remove::<NotShadowReceiver>(); } else { x.insert(NotShadowReceiver); } } Ok(()) }));
    f!("defineMaterial", |_, (name, t): (String, LuaTable)| with(|w| {
        let s = assets::material_spec(w, &format!("material(\"{name}\")"), t)?;
        let mut a = w.resource_mut::<assets::Assets_>();
        a.materials.remove(&name);
        a.inline.insert(name, s);
        Ok(())
    }));
    f!("defineTexture", |_, (name, t): (String, LuaTable)| with(|w| { let s = assets::build_texture(w, &format!("texture(\"{name}\")"), t)?; w.resource_mut::<assets::Assets_>().textures.insert(name, s); Ok(()) }));
    f!("checkMaterial", |lua, name: String| with(|w| assets::material(w, lua, &name).map(|_| ())));
    f!("light", |_, (i, t): (f64, Option<LuaTable>)| with(|w| {
        let e = ent(w, i)?;
        w.entity_mut(e).remove::<(PointLight, SpotLight, RectLight)>();
        let Some(t) = t else { return Ok(()) };
        let o = Opts::new(Some(t), "light");
        let c = o.col("color", Vec3::ONE)?;
        let color = Color::linear_rgb(c.x, c.y, c.z);
        let intensity = o.f("intensity", 1.0)? * env::LIGHT_LUMENS;
        // Shafts need shadows to have edges.
        let shafts = o.flag("shafts", false)?;
        let (range, radius, shadows) = (o.f("range", 20.0)?, o.f("radius", 0.05)?, o.flag("shadows", shafts)?);
        if shafts { w.entity_mut(e).insert(bevy::light::VolumetricLight); } else { w.entity_mut(e).remove::<bevy::light::VolumetricLight>(); }
        match o.s("type")?.as_deref() {
            None | Some("point") => { w.entity_mut(e).insert(PointLight { color, intensity, range, radius, shadow_maps_enabled: shadows, ..default() }); }
            Some("spot") => { let a = o.f("angle", 40.0)?; let soft = o.f("softness", 0.3)?; let outer = (a * 0.5).to_radians().min(1.5); w.entity_mut(e).insert(SpotLight { color, intensity, range, radius, shadow_maps_enabled: shadows, outer_angle: outer, inner_angle: outer * (1.0 - soft.clamp(0.0, 1.0)), ..default() }); }
            Some("rect") => { let s = o.get::<V2>("size")?.map_or(Vec2::ONE, |v| v.0); w.entity_mut(e).insert(RectLight { color, intensity, range, width: s.x, height: s.y }); }
            Some(k) => return err(unknown("light type", k, ["point", "spot", "rect"].into_iter())),
        }
        o.allow(&["angle", "softness", "size"]);
        o.finish()
    }));

    f!("movable", |_, i: f64| with(|w| { let e = ent(w, i)?; w.entity_mut(e).insert(crate::gi::Movable); Ok(()) }));
    f!("bakeLight", |_, t: LuaTable| with(|w| {
        let o = Opts::new(Some(t), "bakeLight");
        let areas = |k: &str, cell: f32| -> LuaResult<Vec<crate::gi::Area>> { o.get::<LuaTable>(k)?.map(|t| t.sequence_values::<LuaTable>().map(|a| { let a = Opts::new(Some(a?), format!("bakeLight {k}")); let r = crate::gi::Area { center: a.v3("center", Vec3::ZERO)?, size: a.v3("size", Vec3::splat(10.0))?.max(Vec3::splat(0.1)), cell: a.f("cell", cell)?.max(0.1) }; a.finish()?; Ok(r) }).collect()).unwrap_or(Ok(vec![])) };
        let scene: String = o.text("scene")?.chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' }).collect();
        let s = crate::gi::Settings { scene: if scene.is_empty() { "scene".into() } else { scene }, volumes: areas("volumes", 1.0)?, probes: areas("probes", 1.0)?, samples: o.u("samples", 512)?.clamp(16, 8192), bounces: o.u("bounces", 3)?.min(12), probe_size: o.u("probeSize", 64)?.clamp(8, 512).next_power_of_two(), boost: o.f("boost", 1.0)? };
        o.finish()?;
        if s.volumes.is_empty() && s.probes.is_empty() { return err("bakeLight: give `volumes` and/or `probes`, each a list of {center, size}"); }
        crate::gi::bake(w, &s).map_err(LuaError::runtime)
    }));
    f!("fogBox", |_, t: LuaTable| with(|w| {
        let o = Opts::new(Some(t), "fogBox");
        let c = o.col("color", Vec3::ONE)?;
        let e = w.spawn((Owned, Name::new("fog"), bevy::light::FogVolume { fog_color: Color::linear_rgb(c.x, c.y, c.z), density_factor: o.f("density", 0.05)?, scattering: o.f("scattering", 0.3)?, absorption: o.f("absorption", 0.1)?, scattering_asymmetry: o.f("forward", 0.6)?, light_intensity: o.f("light", 1.0)?, ..default() }, Transform::from_translation(o.v3("center", Vec3::ZERO)?).with_scale(o.v3("size", Vec3::splat(10.0))?))).id();
        o.finish()?;
        w.resource_mut::<EnvState>().env.shafts = true;
        w.resource_mut::<EnvState>().dirty = true;
        Ok(id(e))
    }));
    f!("decal", |_, (t, parent): (LuaTable, Option<f64>)| with(|w| {
        let o = Opts::new(Some(t), "decal");
        let name = o.s("texture")?.ok_or_else(|| LuaError::runtime("decal needs a `texture`"))?;
        let s = assets::texture(w, &name)?;
        let (p, n) = (o.v3("pos", Vec3::ZERO)?, o.v3("normal", Vec3::Y)?.normalize_or(Vec3::Y));
        let size = o.get::<V2>("size")?.map_or(Vec2::ONE, |v| v.0);
        let depth = o.f("depth", 0.3)?;
        let up = if n.y.abs() > 0.95 { Vec3::NEG_Z } else { Vec3::Y };
        let rot = Transform::IDENTITY.looking_to(-n, up).rotation * Quat::from_rotation_z(o.f("rotate", 0.0)?.to_radians());
        let parent = match parent { Some(p) => Some(ent(w, p)?), None => None };
        o.finish()?;
        let mut e = w.spawn((Owned, Name::new("decal"), Visibility::default(), bevy::light::ClusteredDecal { base_color_texture: s.albedo, normal_map_texture: s.normal, metallic_roughness_texture: s.orm, emissive_texture: s.emissive, ..default() }, Transform { translation: p, rotation: rot, scale: vec3(size.x, size.y, depth * 2.0) }));
        if let Some(p) = parent { e.insert(ChildOf(p)); }
        Ok(id(e.id()))
    }));
    // Physics
    f!("body", |_, (i, t): (f64, LuaTable)| with(|w| { let e = ent(w, i)?; set_body(w, e, t) }));
    f!("removeBody", |_, i: f64| with(|w| { let e = ent(w, i)?; w.entity_mut(e).remove::<(RigidBody, Collider, Walker, Sensor)>(); Ok(()) }));
    f!("getVel", |_, i: f64| with(|w| { let e = ent(w, i)?; Ok(V3(w.get::<LinearVelocity>(e).map_or(Vec3::ZERO, |v| v.0))) }));
    f!("setVel", |_, (i, v): (f64, V3)| with(|w| { let e = ent(w, i)?; w.entity_mut(e).remove::<Sleeping>().insert(LinearVelocity(v.0)); Ok(()) }));
    f!("getSpin", |_, i: f64| with(|w| { let e = ent(w, i)?; Ok(V3(w.get::<AngularVelocity>(e).map_or(Vec3::ZERO, |v| v.0 * 57.29578))) }));
    f!("setSpin", |_, (i, v): (f64, V3)| with(|w| { let e = ent(w, i)?; w.entity_mut(e).remove::<Sleeping>().insert(AngularVelocity(v.0 / 57.29578)); Ok(()) }));
    f!("impulse", |_, (i, v, at): (f64, V3, Option<V3>)| with(|w| {
        let e = ent(w, i)?;
        let Some(m) = w.get::<ComputedMass>(e).map(|m| m.inverse()) else { return err("impulse needs a dynamic body") };
        // Before the first physics step the mass is not known yet; fall back to the authored one.
        let inv = if m > 0.0 { m } else { w.get::<Mass>(e).map_or(1.0, |m| 1.0 / m.0) };
        let t = world_tf(w, e);
        let com = w.get::<ComputedCenterOfMass>(e).map_or(Vec3::ZERO, |c| c.0);
        let spin = at.and_then(|at| { let i = w.get::<ComputedAngularInertia>(e)?; let q = t.to_scale_rotation_translation().1; Some(i.rotated(q).inverse() * (at.0 - t.transform_point3(com)).cross(v.0)) });
        w.entity_mut(e).remove::<Sleeping>();
        if let Some(mut l) = w.get_mut::<LinearVelocity>(e) { l.0 += v.0 * inv; }
        if let (Some(s), Some(mut a)) = (spin, w.get_mut::<AngularVelocity>(e)) { if s.is_finite() { a.0 += s; } }
        Ok(())
    }));
    f!("force", |_, (i, v): (f64, V3)| with(|w| { let e = ent(w, i)?; w.entity_mut(e).remove::<Sleeping>().insert(ConstantForce(v.0)); Ok(()) }));
    f!("gravity", |_, v: V3| with(|w| { w.insert_resource(Gravity(v.0)); Ok(()) }));
    f!("walk", |_, (i, v, dt, o): (f64, V3, f32, Option<LuaTable>)| with(|w| { let e = ent(w, i)?; let (g, n, vy) = walk(w, e, v.0, dt, &Opts::new(o, "walk"))?; Ok((g, V3(n), vy)) }));
    f!("ray", |lua, (from, dir, max, o): (V3, V3, f32, Option<LuaTable>)| with(|w| {
        let o = Opts::new(o, "ray");
        let m = mask(w, o.get("mask")?)?;
        let radius = o.f("radius", 0.0)?;
        let mut f = SpatialQueryFilter::from_mask(m);
        for x in o.get::<Vec<f64>>("ignoreIds")?.unwrap_or_default() { if let Some(e) = Entity::try_from_bits(x as u64) { f.excluded_entities.insert(e); } }
        if !o.flag("sensors", false)? { f.excluded_entities.extend(w.query_filtered::<Entity, With<Sensor>>().iter(w)); }
        o.finish()?;
        let Ok(d) = Dir3::new(dir.0) else { return Ok(None) };
        w.resource_scope(|w, mut q: Mut<Queries>| {
            let s = q.space.get(w).map_err(LuaError::external)?;
            let hit = if radius > 0.0 {
                s.cast_shape(&Collider::sphere(radius), from.0, Quat::IDENTITY, d, &ShapeCastConfig { max_distance: max, ..default() }, &f).map(|h| (h.entity, h.distance, h.normal1, h.point1))
            } else {
                s.cast_ray(from.0, d, max, true, &f).map(|h| (h.entity, h.distance, h.normal, from.0 + *d * h.distance))
            };
            let Some((e, dist, n, p)) = hit else { return Ok(None) };
            let t = lua.create_table_with_capacity(0, 4)?;
            t.set("id", id(e))?; t.set("dist", dist)?; t.set("normal", V3(n))?; t.set("pos", V3(p))?;
            Ok(Some(t))
        })
    }));
    f!("overlap", |_, (p, r, m): (V3, f32, Option<LuaValue>)| with(|w| {
        let f = SpatialQueryFilter::from_mask(mask(w, m)?);
        w.resource_scope(|w, mut q: Mut<Queries>| Ok(q.space.get(w).map_err(LuaError::external)?.shape_intersections(&Collider::sphere(r), p.0, Quat::IDENTITY, &f).into_iter().map(id).collect::<Vec<_>>()))
    }));
    // Multiplayer
    f!("netHost", |_, (port, most, name): (u16, usize, String)| with(|w| {
        let n = crate::net::Net::host(port, most.clamp(2, 64), &name, game_key(w)).map_err(LuaError::runtime)?;
        let p = n.port();
        w.insert_resource(Online(n));
        Ok(p)
    }));
    f!("netJoin", |_, (addr, name): (String, String)| with(|w| { let n = crate::net::Net::join(&addr, &name, game_key(w)).map_err(LuaError::runtime)?; w.insert_resource(Online(n)); Ok(()) }));
    f!("netLeave", |_, ()| with(|w| { w.remove_resource::<Online>(); Ok(()) }));
    f!("netInfo", |lua, ()| with(|w| {
        let Some(n) = w.get_resource::<Online>() else { return Ok(None) };
        let t = lua.create_table()?;
        t.set("me", n.0.me)?;
        t.set("host", n.0.host)?;
        let l = lua.create_table()?;
        for (id, name, ping) in n.0.players() { let p = lua.create_table()?; p.set("id", id)?; p.set("name", name)?; p.set("ping", ping)?; l.push(p)?; }
        t.set("players", l)?;
        Ok(Some(t))
    }));
    f!("netSend", |_, (to, but, v, sure): (Option<u16>, Option<u16>, LuaValue, bool)| with(|w| { let mut b = Vec::new(); crate::net::pack(&v, &mut b, 0)?; if let Some(mut n) = w.get_resource_mut::<Online>() { n.0.send(to, but, &b, sure); } Ok(()) }));
    f!("netPoll", |lua, ()| with(|w| {
        let l = lua.create_table()?;
        let Some(mut n) = w.get_resource_mut::<Online>() else { return Ok(l) };
        for e in n.0.poll() {
            let t = lua.create_table()?;
            use crate::net::Event::*;
            match e {
                Joined(id, name) => { t.set("kind", "joined")?; t.set("id", id)?; t.set("name", name)?; }
                Left(id, name) => { t.set("kind", "left")?; t.set("id", id)?; t.set("name", name)?; }
                Failed(why) => { t.set("kind", "failed")?; t.set("why", why)?; }
                // What a stranger sends may be anything; only what can be read is passed on.
                Message(id, b) => { let Ok(v) = crate::net::unpack(lua, &mut &b[..], 0) else { continue }; t.set("kind", "message")?; t.set("id", id)?; t.set("value", v)?; }
            }
            l.push(t)?;
        }
        Ok(l)
    }));
    // Vehicles
    f!("vehicle", |_, (i, t): (f64, LuaTable)| with(|w| {
        let e = ent(w, i)?;
        let o = Opts::new(Some(t), "vehicle");
        if w.get::<RigidBody>(e) != Some(&RigidBody::Dynamic) { return err("vehicle: the entity needs `body = { type = \"dynamic\", mass = ... }`"); }
        let mut wheels = Vec::new();
        for t in o.get::<Vec<LuaTable>>("wheels")?.unwrap_or_default() {
            let t = Opts::new(Some(t), "vehicle wheel");
            let show = match t.get::<f64>("show")? { Some(s) => { let s = ent(w, s)?; Some((s, w.get::<Transform>(s).copied().unwrap_or_default())) } None => None };
            wheels.push(crate::sim::Wheel { at: t.v3("pos", Vec3::ZERO)?, radius: t.f("radius", 0.35)?.max(0.02), steer: t.f("steer", 0.0)?, drive: t.flag("drive", false)?, hand: t.flag("handbrake", false)?, show, ..default() });
            t.finish()?;
        }
        if wheels.is_empty() { return err("vehicle needs `axles` or `wheels`"); }
        let v = crate::sim::Vehicle { wheels, travel: o.f("travel", 0.3)?.max(0.02), stiff: o.f("stiffness", 1.0)?, damp: o.f("damping", 1.0)?, grip: o.f("grip", 1.15)?, power: o.f("power", 8.0)?, brakes: o.f("brakes", 11.0)?, top: o.f("topSpeed", 45.0)?.max(1.0), down: o.f("downforce", 1.0)?, ..default() };
        o.finish()?;
        w.entity_mut(e).insert((v, SleepingDisabled));
        Ok(())
    }));
    f!("driveVehicle", |_, (i, a, s, b, h): (f64, f32, f32, f32, f32)| with(|w| {
        let e = ent(w, i)?;
        let Some(mut v) = w.get_mut::<crate::sim::Vehicle>(e) else { return err("drive: not a vehicle; make it one with world.vehicle") };
        (v.throttle, v.steer, v.brake, v.hand) = (a, s, b, h);
        Ok(())
    }));
    f!("vehicleState", |lua, i: f64| with(|w| {
        let e = ent(w, i)?;
        let Some(v) = w.get::<crate::sim::Vehicle>(e) else { return Ok(None) };
        let t = lua.create_table()?;
        t.set("speed", v.speed)?;
        let l = lua.create_table()?;
        for x in &v.wheels { let q = lua.create_table()?; q.set("grounded", x.grounded)?; q.set("slip", x.slip)?; q.set("squeeze", x.squeeze / v.travel)?; l.push(q)?; }
        t.set("grounded", v.wheels.iter().filter(|x| x.grounded).count())?;
        t.set("slip", v.wheels.iter().fold(0.0f32, |a, x| a.max(x.slip)))?;
        t.set("wheels", l)?;
        Ok(Some(t))
    }));
    // Water
    f!("waterSheet", |_, reach: f32| Ok(super::geo_api::G(crate::sim::sheet(reach.clamp(20.0, 20000.0)))));
    f!("water", |lua, (i, t): (f64, LuaTable)| with(|w| {
        let e = ent(w, i)?;
        let o = Opts::new(Some(t), "water");
        let half = o.get::<V2>("size")?.map_or(Vec2::INFINITY, |v| v.0 * 0.5);
        let c = o.v3("center", Vec3::ZERO)?;
        let (h, len, steep) = (o.f("waves", 0.3)?.max(0.0), o.f("length", 18.0)?.max(0.5), o.f("choppy", 0.8)?.clamp(0.0, 1.4));
        let dir = o.f("direction", 30.0)?.to_radians();
        let flow = o.v3("flow", Vec3::ZERO)?;
        let level = o.f("level", 0.0)?;
        o.finish()?;
        // One swell and smaller waves across it, as wind makes them.
        let waves: Vec<crate::sim::Wave> = [(1.0f32, 0.42f32, 0.0f32), (0.61, 0.24, 24.0), (0.4, 0.15, -37.0), (0.26, 0.09, 52.0), (0.17, 0.06, -64.0), (0.105, 0.04, 14.0)].into_iter().map(|(l, a, turn)| { let d = dir + turn.to_radians(); crate::sim::Wave { dir: vec2(-d.sin(), -d.cos()), height: h * a, length: len * l, steep } }).collect();
        let t = lua.create_table()?;
        for x in &waves { t.push(LuaValue::Table({ let q = lua.create_table()?; for v in [x.dir.x, x.dir.y, x.height, x.length] { q.push(v)?; } q }))?; }
        w.resource_mut::<crate::sim::Sea>().list.retain(|x| x.entity != e);
        w.resource_mut::<crate::sim::Sea>().list.push(crate::sim::Water { level, center: c.xz(), half, waves, flow, entity: e });
        Ok(t)
    }));
    f!("materialHas", |_, (i, n): (f64, String)| with(|w| { let e = ent(w, i)?; let l = shown(w, e); Ok(l.iter().any(|x| w.resource::<assets::Assets_>().mat_specs.get(&x.1).is_some_and(|s| s.uniforms.iter().any(|u| u.0 == n)))) }));
    f!("waterDepth", |_, p: V3| with(|w| { let t = w.resource::<Time<Virtual>>().elapsed_secs_wrapped(); Ok(w.resource::<crate::sim::Sea>().depth(p.0, t)) }));
    f!("float", |_, (i, d): (f64, f32)| with(|w| { let e = ent(w, i)?; w.entity_mut(e).insert(crate::sim::Buoyancy(d.max(0.02))); Ok(()) }));
    // Ropes and cloth
    f!("strand", |lua, (name, t): (String, LuaTable)| with(|w| {
        let o = Opts::new(Some(t), name.as_str());
        let mesh = w.resource_mut::<Assets<Mesh>>().add(Mesh::from(Triangle3d::default()));
        let mut s = if name == "rope" {
            let l = o.get::<Vec<V3>>("points")?.unwrap_or_default();
            crate::sim::Strand::rope(l.into_iter().map(|p| p.0).collect(), o.f("length", 1.0)?.max(0.01), o.f("radius", 0.02)?.max(0.001), mesh.clone())
        } else {
            let size = o.get::<V2>("size")?.map_or(vec2(2.0, 2.0), |v| v.0).max(Vec2::splat(0.01));
            let cell = o.f("cell", size.max_element() / 20.0)?.max(size.max_element() / 60.0);
            let n = (size / cell).round().max(Vec2::splat(2.0)).as_usizevec2() + 1;
            let at = bevy::math::Affine3A::from_rotation_translation(o.get::<Rot>("rot")?.map_or(Quat::IDENTITY, |r| r.0), o.v3("pos", Vec3::ZERO)?);
            crate::sim::Strand::cloth(at, size, n.x, n.y, o.f("stiffness", 0.5)?.clamp(0.0, 1.0), mesh.clone())
        };
        let (wide, tall) = (s.wide, s.tall);
        // A pin is a place on it from 0 to 1, and what holds it there.
        for p in o.get::<Vec<LuaTable>>("pins")?.unwrap_or_default() {
            let (u, v): (f32, f32) = (p.get("u")?, p.get("v")?);
            let i = (v.clamp(0.0, 1.0) * (tall - 1) as f32).round() as usize * wide + (u.clamp(0.0, 1.0) * (wide - 1) as f32).round() as usize;
            let to = match p.get::<Option<f64>>("to")? { Some(x) => Some(ent(w, x)?), None => None };
            let at = match p.get::<Option<V3>>("at")? { Some(a) => a.0, None => match to { Some(e) => world_tf(w, e).inverse().transform_point3(s.p[i]), None => s.p[i] } };
            s.pins.push((i, to, at));
        }
        s.wind = o.v3("wind", Vec3::ZERO)?;
        s.damp = o.f("damping", s.damp)?;
        for x in o.get::<Vec<f64>>("ignore")?.unwrap_or_default() { s.ignore.push(ent(w, x)?); }
        let v: Option<LuaValue> = o.get("material")?;
        let name = match assets::swap(w, v.as_ref(), &[])? { assets::Swap::All(s) => s, _ => "#8a7a60 rough=0.9".into() };
        let m = assets::material(w, lua, &name)?;
        let shadows = o.flag("shadows", true)?;
        o.finish()?;
        let mut x = w.spawn((Owned, s, Name::new(name), Transform::IDENTITY, Visibility::default(), Mesh3d(mesh), bevy::camera::visibility::NoFrustumCulling));
        if !shadows { x.insert(NotShadowCaster); }
        m.insert(&mut x);
        Ok(id(x.id()))
    }));
    f!("strandSet", |_, (i, k, v): (f64, String, LuaValue)| with(|w| {
        let e = ent(w, i)?;
        let Some(mut s) = w.get_mut::<crate::sim::Strand>(e) else { return err("not a rope or cloth") };
        match (k.as_str(), &v) {
            ("wind", LuaValue::Vector(p)) => s.wind = vec3(p.x(), p.y(), p.z()),
            ("release", LuaValue::Nil) => s.pins.clear(),
            ("release", v) => { let n = v.as_usize().unwrap_or(0); if n >= 1 && n <= s.pins.len() { s.pins.remove(n - 1); } }
            _ => return err(unknown("rope or cloth", &k, ["wind", "release"].into_iter())),
        }
        Ok(())
    }));
    f!("strandPoint", |_, (i, u, v): (f64, f32, f32)| with(|w| { let e = ent(w, i)?; let Some(s) = w.get::<crate::sim::Strand>(e) else { return err("not a rope or cloth") }; let k = (v.clamp(0.0, 1.0) * (s.tall - 1) as f32).round() as usize * s.wide + (u.clamp(0.0, 1.0) * (s.wide - 1) as f32).round() as usize; Ok(V3(s.p[k])) }));
    f!("joint", |_, t: LuaTable| with(|w| {
        let o = Opts::new(Some(t), "joint");
        let (Some(a), Some(b)) = (o.get::<f64>("a")?, o.get::<f64>("b")?) else { return err("joint needs entities `a` and `b`") };
        let (a, b) = (ent(w, a)?, ent(w, b)?);
        let (pa, pb, axis) = (o.v3("anchorA", Vec3::ZERO)?, o.v3("anchorB", Vec3::ZERO)?, o.v3("axis", Vec3::Y)?.normalize_or(Vec3::Y));
        let (lo, hi) = (o.get::<f32>("min")?, o.get::<f32>("max")?);
        let kind = o.s("type")?.unwrap_or("fixed".into());
        let collide = o.flag("collide", false)?;
        let swing = o.get::<f32>("swing")?;
        let motor = o.get::<f32>("motor")?;
        let e = match kind.as_str() {
            "fixed" => w.spawn(FixedJoint::new(a, b).with_local_anchor1(pa).with_local_anchor2(pb)).id(),
            "hinge" => {
                let mut j = RevoluteJoint::new(a, b).with_local_anchor1(pa).with_local_anchor2(pb).with_hinge_axis(axis);
                if let (Some(l), Some(h)) = (lo, hi) { j = j.with_angle_limits(l.to_radians(), h.to_radians()); }
                if let Some(m) = motor { j = j.with_motor(AngularMotor::default().with_target_velocity(m.to_radians()).with_max_torque(o.f("force", 1000.0)?)); }
                w.spawn(j).id()
            }
            "ball" => { let mut j = SphericalJoint::new(a, b).with_local_anchor1(pa).with_local_anchor2(pb).with_twist_axis(axis); if let Some(s) = swing { j = j.with_swing_limits(-s.to_radians(), s.to_radians()); } w.spawn(j).id() }
            "slider" => { let mut j = PrismaticJoint::new(a, b).with_local_anchor1(pa).with_local_anchor2(pb).with_slider_axis(axis); if let (Some(l), Some(h)) = (lo, hi) { j = j.with_limits(l, h); } w.spawn(j).id() }
            "rope" => w.spawn(DistanceJoint::new(a, b).with_local_anchor1(pa).with_local_anchor2(pb).with_limits(lo.unwrap_or(0.0), hi.unwrap_or(1.0))).id(),
            k => return err(unknown("joint type", k, ["fixed", "hinge", "ball", "slider", "rope"].into_iter())),
        };
        o.allow(&["force"]);
        o.finish()?;
        let mut x = w.entity_mut(e);
        x.insert(Owned);
        if !collide { x.insert(JointCollisionDisabled); }
        Ok(id(e))
    }));

    // Animation
    f!("play", |lua, (i, clip, t): (f64, String, Option<LuaTable>)| with(|w| {
        let e = ent(w, i)?;
        let o = Opts::new(t, "play");
        let p = Play { layer: o.s("layer")?.unwrap_or("base".into()), fade: o.f("fade", 0.2)?, speed: o.f("speed", 1.0)?, weight: o.f("weight", 1.0)?, looped: o.get("loop")?, restart: o.flag("restart", false)?, mask: match o.get::<LuaValue>("mask")? { None => vec![], Some(LuaValue::String(s)) => vec![s.to_string_lossy()], Some(v) => Vec::<String>::from_lua(v, lua)? }, additive: o.flag("additive", false)?, start: o.f("start", 0.0)?, blend: o.flag("blend", false)? };
        o.finish()?;
        let Some(sk) = w.get::<Animator>(e).map(|a| a.skel.clone()) else { return err(format!("play(\"{clip}\"): this entity's model has no skeleton")) };
        let c = clip_for(w, &sk, &clip)?;
        w.get_mut::<Animator>(e).unwrap().play(c, &p)
    }));
    f!("stopAnim", |_, (i, layer, fade): (f64, Option<String>, Option<f32>)| with(|w| { let e = ent(w, i)?; if let Some(mut a) = w.get_mut::<Animator>(e) { a.stop(layer.as_deref().unwrap_or("base"), fade.unwrap_or(0.2)); } Ok(()) }));
    f!("playing", |lua, i: f64| with(|w| { let e = ent(w, i)?; let t = lua.create_table()?; if let Some(a) = w.get::<Animator>(e) { for (l, c, p, k) in a.playing() { let x = lua.create_table()?; x.set("layer", l)?; x.set("clip", c)?; x.set("phase", p)?; x.set("weight", k)?; t.push(x)?; } } Ok(t) }));
    f!("animSpeed", |_, (i, s): (f64, f32)| with(|w| { let e = ent(w, i)?; if let Some(mut a) = w.get_mut::<Animator>(e) { a.speed = s; } Ok(()) }));
    f!("bone", |_, (i, n): (f64, String)| with(|w| { let e = ent(w, i)?; let Some(a) = w.get::<Animator>(e) else { return err("this entity's model has no skeleton") }; Ok(id(a.joints[a.skel.find(&n)?])) }));
    f!("turnBone", |_, (i, n, r): (f64, String, Option<Rot>)| with(|w| { let e = ent(w, i)?; let Some(mut a) = w.get_mut::<Animator>(e) else { return err("this entity's model has no skeleton") }; let b = a.skel.find(&n)?; match r { Some(r) => a.offsets.insert(b, r.0), None => a.offsets.remove(&b) }; Ok(()) }));
    f!("ik", |_, (i, n, t): (f64, String, Option<LuaTable>)| with(|w| {
        let e = ent(w, i)?;
        let Some(mut a) = w.get_mut::<Animator>(e) else { return err("this entity's model has no skeleton") };
        let Some(t) = t else { a.ik.remove(&n); return Ok(()) };
        let b = a.skel.find(&n)?;
        let o = Opts::new(Some(t), "ik");
        let weight = o.f("weight", 1.0)?;
        let k = if let Some(l) = o.get::<V3>("lookAt")? { Ik::Look { bone: b, target: l.0, weight, limit: o.f("limit", 80.0)? } } else {
            let Some(p) = o.get::<V3>("target")? else { return err("ik needs `target` (reach) or `lookAt`") };
            Ik::Reach { end: b, target: p.0, pole: o.get::<V3>("pole")?.map(|v| v.0), weight, rot: o.get::<Rot>("rot")?.map(|r| r.0) }
        };
        o.finish()?;
        a.ik.insert(n, k);
        Ok(())
    }));
    f!("ragdoll", |_, (i, push): (f64, Option<V3>)| with(|w| { let e = ent(w, i)?; ragdoll(w, e, push.map_or(Vec3::ZERO, |p| p.0)) }));

    // Camera, environment, input, time
    f!("camera", |_, ()| with(|w| { let e = w.query_filtered::<Entity, With<MainCamera>>().single(w).map_err(LuaError::external)?; Ok(id(e)) }));
    f!("setLens", |_, t: LuaTable| with(|w| {
        let e = w.query_filtered::<Entity, With<MainCamera>>().single(w).map_err(LuaError::external)?;
        let o = Opts::new(Some(t), "camera");
        let mut p = w.get_mut::<Projection>(e).unwrap();
        if let Some(h) = o.get::<f32>("ortho")? {
            *p = Projection::Orthographic(OrthographicProjection { scaling_mode: bevy::camera::ScalingMode::FixedVertical { viewport_height: h.max(0.01) }, near: o.f("near", -500.0)?, far: o.f("far", 2000.0)?, ..OrthographicProjection::default_3d() });
            o.allow(&["fov"]);
        } else {
            let old = if let Projection::Perspective(p) = &*p { p.clone() } else { PerspectiveProjection { near: 0.05, far: 20_000.0, ..default() } };
            *p = Projection::Perspective(PerspectiveProjection { fov: o.get::<f32>("fov")?.map_or(old.fov, |f| f.clamp(1.0, 170.0).to_radians()), near: o.f("near", old.near)?, far: o.f("far", old.far)?, ..old });
        }
        o.finish()
    }));
    f!("project", |_, p: V3| with(|w| { let (c, t) = w.query_filtered::<(&Camera, &Transform), With<MainCamera>>().single(w).map_err(LuaError::external)?; Ok(c.world_to_viewport(&GlobalTransform::from(*t), p.0).ok().map(|v| V3((v / w.resource::<bevy::ui::UiScale>().0).extend(0.0)))) }));
    f!("cursorRay", |_, ()| with(|w| {
        let fake = w.get_resource::<FakeMouse>().and_then(|f| f.cursor);
        let cur = fake.or_else(|| w.query::<&Window>().iter(w).next().and_then(|x| x.cursor_position()));
        let (c, t) = w.query_filtered::<(&Camera, &Transform), With<MainCamera>>().single(w).map_err(LuaError::external)?;
        let p = cur.or_else(|| c.logical_viewport_size().map(|s| s * 0.5)).unwrap_or_default();
        Ok(c.viewport_to_world(&GlobalTransform::from(*t), p).ok().map(|r| (V3(r.origin), V3(*r.direction))).unwrap_or((V3(t.translation), V3(*t.forward()))))
    }));
    f!("screenSize", |_, ()| with(|w| { let c = w.query_filtered::<&Camera, With<MainCamera>>().single(w).map_err(LuaError::external)?; let s = c.logical_viewport_size().unwrap_or(vec2(1280.0, 720.0)); let k = w.resource::<bevy::ui::UiScale>().0; Ok(V3((s / k).extend(0.0))) }));
    f!("env", |_, t: LuaTable| with(|w| set_env(w, t)));
    // Sound
    f!("sound", |_, (n, pos, follow, vol, pitch, looped, fade): (LuaValue, Option<V3>, Option<f64>, f32, f32, Option<bool>, f32)| with(|w| {
        let (name, c) = match &n { LuaValue::String(s) => { let s = s.to_string_lossy(); let c = crate::audio::clip(w, &s)?; (s, c) } LuaValue::Table(t) => ("inline".into(), crate::audio::inline(w, "inline sound", t)?), v => return err(format!("sound: expected a name or definition, got {}", describe(v))) };
        let e = match follow { Some(f) => Some(ent(w, f)?), None => None };
        let p = pos.map(|p| p.0).or_else(|| e.map(|e| world_tf(w, e).translation.into()));
        Ok(crate::audio::play(w, &name, &c, p, e, vol, pitch, looped, fade))
    }));
    f!("soundCtl", |_, (i, stop, vol, pitch): (u32, Option<f32>, Option<f32>, Option<f32>)| with(|w| { crate::audio::control(w, i, stop, vol, pitch); Ok(()) }));
    f!("volumes", |_, (all, music): (f32, f32)| with(|w| { crate::audio::volumes(w, all.clamp(0.0, 4.0), music.clamp(0.0, 4.0)); Ok(()) }));
    f!("smoothing", |_, k: u8| with(|w| { let mut e = w.resource_mut::<EnvState>(); if e.smoothing != k { e.smoothing = k; e.dirty = true; } Ok(()) }));
    // The key, button or trigger that went down this frame.
    f!("anyKey", |_, ()| with(|w| {
        let keys = w.resource::<ButtonInput<KeyCode>>();
        if let Some(n) = KEYS.iter().find(|n| key(n).is_some_and(|k| keys.just_pressed(k))) { return Ok(Some(n.to_string())); }
        let mouse = w.resource::<ButtonInput<MouseButton>>();
        if let Some(n) = MOUSE.iter().find(|n| button(n).is_some_and(|k| mouse.just_pressed(k))) { return Ok(Some(n.to_string())); }
        Ok(PADS.iter().find(|n| pad(n).is_some_and(|b| w.query::<&Gamepad>().iter(w).any(|g| g.just_pressed(b)))).map(|n| n.to_string()))
    }));
    f!("padUsed", |_, ()| with(|w| Ok(w.query::<&Gamepad>().iter(w).any(|g| g.get_just_pressed().next().is_some() || g.left_stick().length() > 0.3 || g.right_stick().length() > 0.3))));
    f!("rumble", |_, (strong, weak, time): (f32, f32, f32)| with(|w| {
        use bevy::input::gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest};
        let l: Vec<Entity> = w.query_filtered::<Entity, With<Gamepad>>().iter(w).collect();
        for gamepad in l { w.write_message(GamepadRumbleRequest::Add { duration: std::time::Duration::from_secs_f32(time.clamp(0.01, 5.0)), intensity: GamepadRumbleIntensity { strong_motor: strong.clamp(0.0, 1.0), weak_motor: weak.clamp(0.0, 1.0) }, gamepad }); }
        Ok(())
    }));
    // Light added to all of an entity's surfaces for a moment; nothing takes it off again.
    f!("flash", |_, (i, c): (f64, Option<V3>)| with(|w| {
        let e = ent(w, i)?;
        let Some(c) = c else {
            if let Some(f) = w.entity_mut(e).take::<Flashed>() { for (m, old) in f.0 { mat::edit(w, &m, |q| q.emissive = old.extend(q.emissive.w)); } }
            return Ok(());
        };
        if w.get::<Flashed>(e).is_none() {
            let mut all = vec![e];
            let mut k = 0;
            while k < all.len() { if let Some(c) = w.get::<Children>(all[k]) { all.extend(c.iter().filter(|c| w.get::<super::Owned>(*c).is_some())); } k += 1; }
            let mut l: Vec<(Mat, Vec3)> = Vec::new();
            for x in all {
                make_unique(w, x);
                for p in parts(w, x) { if let Some(m) = mat_of(w, p) && !l.iter().any(|x| x.0 == m) { let mut old = Vec3::ZERO; mat::edit(w, &m, |q| old = q.emissive.truncate()); l.push((m, old)); } }
            }
            w.entity_mut(e).insert(Flashed(l));
        }
        let l: Vec<(Mat, Vec3)> = w.get::<Flashed>(e).unwrap().0.iter().map(|x| (x.0.clone(), x.1)).collect();
        for (m, old) in l { mat::edit(w, &m, |q| q.emissive = (old + c.0).extend(q.emissive.w)); }
        Ok(())
    }));
    // Interface
    f!("ui", |_, (s, t): (String, Option<LuaTable>)| with(|w| crate::ui::set(w, &s, t)));
    f!("uiUpdate", |_, (s, i, t): (String, String, LuaTable)| with(|w| crate::ui::update(w, &s, &i, t)));
    f!("uiClicks", |_, ()| with(|w| Ok(std::mem::take(&mut w.resource_mut::<crate::ui::Ui>().clicks).into_iter().map(|c| vec![c.0, c.1]).collect::<Vec<_>>())));
    // Navigation
    f!("nav", |_, t: LuaTable| with(|w| {
        let o = Opts::new(Some(t), "nav");
        let (c, s) = (o.v3("center", Vec3::ZERO)?, o.v3("size", vec3(60.0, 20.0, 60.0))?);
        let st = crate::nav::Settings { min: c - s * 0.5, max: c + s * 0.5, cell: o.f("cell", 0.5)?.max(0.1), radius: o.f("radius", 0.35)?, height: o.f("height", 1.8)?, step: o.f("step", 0.4)?, slope: o.f("slope", 48.0)? };
        let ignore = { let m = o.get("ignore")?; match m { Some(m) => mask(w, Some(m))?, None => 0 } };
        o.finish()?;
        let mut f = SpatialQueryFilter::from_mask(!ignore);
        // Only fixed geometry counts; things that move are avoided at run time.
        let skip: Vec<Entity> = w.query::<(Entity, &RigidBody, Has<Sensor>)>().iter(w).filter(|x| *x.1 != RigidBody::Static || x.2).map(|x| x.0).collect();
        f.excluded_entities.extend(skip);
        let g = w.resource_scope(|w, mut q: Mut<Queries>| -> LuaResult<_> { crate::nav::Grid::build(&q.space.get(w).map_err(LuaError::external)?, &f, &st).map_err(|e| LuaError::runtime(format!("nav: {e}"))) })?;
        let n = g.cells();
        let mut v = w.resource_mut::<crate::nav::Navs>();
        v.0.push(g);
        Ok((v.0.len(), n))
    }));
    f!("navPath", |_, (i, a, b): (usize, V3, V3)| with(|w| Ok(w.resource::<crate::nav::Navs>().0.get(i - 1).and_then(|g| g.path(a.0, b.0)).map(|p| p.into_iter().map(V3).collect::<Vec<_>>()))));
    f!("navSnap", |_, (i, a, r, from): (usize, V3, f32, Option<V3>)| with(|w| Ok(w.resource::<crate::nav::Navs>().0.get(i - 1).and_then(|g| g.snap(a.0, r, from.map(|v| v.0))).map(V3))));
    f!("navRandom", |_, (i, a, r, f): (usize, V3, f32, LuaFunction)| { let nums: Vec<f32> = (0..80).map(|_| f.call::<f32>(())).collect::<LuaResult<_>>()?; with(|w| { let mut k = 0; Ok(w.resource::<crate::nav::Navs>().0.get(i - 1).and_then(|g| g.random(a.0, r, &mut || { k += 1; nums[(k - 1) % nums.len()] })).map(V3)) }) });
    // Terrain
    f!("terrain", |lua, (name, t): (String, LuaTable)| with(|w| crate::terrain::load(w, lua, &name, t)));
    f!("terrainSettle", |_, ()| with(|w| { crate::terrain::settle(w); Ok(()) }));
    f!("ground", |_, (x, z): (f32, f32)| with(|w| {
        let Some(mut t) = w.remove_resource::<crate::terrain::Terrain>() else { return Ok(None) };
        let r = t.height(w, x, z);
        w.insert_resource(t);
        r.map(Some).map_err(LuaError::runtime)
    }));
    f!("clearScatter", |_, (a, b, r, tall): (V3, V3, f32, f32)| with(|w| crate::terrain::clear(w, a.0, b.0, r, tall).map_err(LuaError::runtime)));
    f!("stamp", |_, (a, b, r, soft, crater): (V3, V3, f32, f32, Option<f32>)| with(|w| crate::terrain::stamp(w, a.0, b.0, r, soft, crater).map_err(LuaError::runtime)));
    // Effects
    f!("fxDef", |lua, (name, t): (String, LuaTable)| with(|w| { let d = crate::fx::parse(w, lua, &name, t)?; let mut c = w.resource_mut::<crate::fx::Cache>(); c.defs.entry(String::new()).or_default().push(d); Ok(c.defs[""].len()) }));
    f!("fx", |lua, (h, pos, rot, scale, parent, seed, user): (usize, V3, Rot, V3, Option<f64>, u32, Option<LuaTable>)| with(|w| {
        let d = w.resource::<crate::fx::Cache>().defs[""][h - 1].clone();
        let p = match parent { Some(p) => Some(ent(w, p)?), None => None };
        let u = match user { Some(t) => t.pairs::<String, LuaValue>().map(|p| { let (k, v) = p?; Ok((k, uniform(&v, lua)?.0)) }).collect::<LuaResult<Vec<_>>>()?, None => vec![] };
        Ok(id(crate::fx::spawn(w, &d, Transform { translation: pos.0, rotation: rot.0, scale: scale.0 }, p, seed, &u)?))
    }));
    f!("fxCtl", |_, (i, stop, rate, attract): (f64, Option<bool>, Option<f32>, Option<V3>)| with(|w| {
        let e = ent(w, i)?;
        if let Some(mut m) = w.get_mut::<crate::fx::Emitter>(e) { if let Some(s) = stop { m.stopped = s; } if let Some(r) = rate { m.rate = r.max(0.0); } if let Some(a) = attract { m.attract = Some(a.0); } }
        Ok(())
    }));
    f!("trail", |lua, (i, t): (f64, LuaTable)| with(|w| {
        let e = ent(w, i)?;
        let o = Opts::new(Some(t), "trail");
        let width = o.f("width", 0.1)?;
        let c = o.get::<Col>("color")?.map_or(Vec4::ONE, |c| c.0);
        let r = crate::fx::Ribbon::new(e, o.v3("offset", Vec3::ZERO)?, vec2(width, o.f("endWidth", 0.0)?), o.f("life", 0.4)?.max(0.02), o.get::<V3>("normal")?.map(|n| n.0.normalize_or(Vec3::Y)), c);
        let m = assets::material(w, lua, &o.s("material")?.unwrap_or("trail".into()))?;
        o.finish()?;
        let mesh = w.resource_mut::<Assets<Mesh>>().add(Mesh::from(Triangle3d::default()));
        let mut x = w.spawn((Owned, r, Name::new("trail"), Transform::IDENTITY, Visibility::default(), Mesh3d(mesh), bevy::camera::visibility::NoFrustumCulling, NotShadowCaster));
        m.insert(&mut x);
        Ok(id(x.id()))
    }));
    f!("post", |_, (name, t): (String, Option<LuaTable>)| with(|w| {
        let Some(t) = t else { w.resource_mut::<crate::post::Effects>().list.retain(|e| e.name != name); return Ok(()) };
        let what = format!("effect \"{name}\"");
        let t = super::with_base(w, "post", &what, t)?;
        let o = Opts::new(Some(t), what.as_str());
        let hdr = match o.s("stage")?.as_deref() { None | Some("final") => false, Some("light") => true, Some(k) => return err(unknown(&format!("{what} stage"), k, ["final", "light"].into_iter())) };
        let (code, functions, order) = (o.text("code")?, o.text("functions")?, o.f("order", 0.0)?);
        let scale = o.f("scale", 1.0)?.clamp(0.1, 1.0);
        let u = uniforms(o.get("uniforms")?, &what, 16)?;
        let mut tex = Vec::new();
        if let Some(t) = o.get::<LuaTable>("textures")? {
            for p in t.pairs::<String, String>() { let (k, v) = p?; ident(&k, &what)?; let s = assets::texture(w, &v)?; tex.push((k, s.albedo.ok_or_else(|| LuaError::runtime(format!("{what}: {v} has no albedo map")))?)); }
            if tex.len() > crate::post::MAX_TEXTURES { return err(format!("{what}: at most {} textures", crate::post::MAX_TEXTURES)); }
        }
        o.finish()?;
        crate::post::set(w, &name, hdr, order, scale, &code, &functions, u, tex).map_err(|e| LuaError::runtime(format!("{what}: shader error in {e}")))
    }));
    f!("postSet", |lua, (name, k, v): (String, String, LuaValue)| with(|w| {
        let v = uniform(&v, lua)?.0;
        let mut fx = w.resource_mut::<crate::post::Effects>();
        let Some(e) = fx.list.iter_mut().find(|e| e.name == name) else { return err(format!("no effect named \"{name}\"")) };
        let names: Vec<String> = e.uniforms.iter().map(|u| u.0.clone()).collect();
        match e.uniforms.iter_mut().find(|u| u.0 == k) { Some(u) => { u.1 = v; Ok(()) } None => err(unknown(&format!("effect \"{name}\" uniforms"), &k, names.iter().map(|s| s.as_str()))) }
    }));
    f!("sunDir", |_, ()| with(|w| Ok(V3(w.resource::<EnvState>().env.sun_dir()))));
    f!("key", |_, (n, how): (String, u8)| with(|w| {
        fn read<T: Copy + Eq + std::hash::Hash + Send + Sync + 'static>(i: &ButtonInput<T>, k: T, how: u8) -> bool { match how { 0 => i.pressed(k), 1 => i.just_pressed(k), _ => i.just_released(k) } }
        if let Some(k) = key(&n) { return Ok(read(w.resource::<ButtonInput<KeyCode>>(), k, how)); }
        if let Some(b) = button(&n) { return Ok(read(w.resource::<ButtonInput<MouseButton>>(), b, how)); }
        if let Some(b) = pad(&n) { return Ok(w.query::<&Gamepad>().iter(w).any(|g| match how { 0 => g.pressed(b), 1 => g.just_pressed(b), _ => g.just_released(b) })); }
        err(format!("unknown key \"{n}\". Use letters, digits, Space, Shift, Ctrl, Alt, Tab, Enter, Escape, Up/Down/Left/Right, F1-F12, Mouse1-Mouse5, PadA/B/X/Y/LB/RB/LT/RT/Start/Select/Up/Down/Left/Right"))
    }));
    f!("sticks", |_, ()| with(|w| { let g = w.query::<&Gamepad>().iter(w).next(); Ok(g.map_or((V3(Vec3::ZERO), V3(Vec3::ZERO)), |g| (V3(g.left_stick().extend(0.0)), V3(g.right_stick().extend(0.0))))) }));
    f!("mouse", |_, ()| with(|w| {
        let fake = w.get_resource::<FakeMouse>().map(|f| (f.delta, f.wheel)).unwrap_or_default();
        let d = w.get_resource::<AccumulatedMouseMotion>().map_or(Vec2::ZERO, |m| m.delta) + fake.0;
        let s = w.get_resource::<AccumulatedMouseScroll>().map_or(0.0, |m| m.delta.y) + fake.1;
        Ok((V3(d.extend(0.0)), s))
    }));
    f!("grabMouse", |_, on: bool| with(|w| {
        if let Some(mut c) = w.query::<&mut bevy::window::CursorOptions>().iter_mut(w).next() { c.visible = !on; c.grab_mode = if on { bevy::window::CursorGrabMode::Locked } else { bevy::window::CursorGrabMode::None }; }
        Ok(())
    }));
    // The pause menu and what players may set there
    f!("menu", |_, on: bool| with(|w| {
        w.resource_mut::<super::MenuOpen>().0 = on;
        let mut t = w.resource_mut::<Time<Virtual>>();
        if on { t.pause() } else { t.unpause() }
        Ok(())
    }));
    f!("host", |_, ()| with(|w| Ok(if w.contains_resource::<crate::studio::Studio>() { "editor" } else if w.query_filtered::<(), With<bevy::window::PrimaryWindow>>().iter(w).next().is_some() { "window" } else { "test" })));
    f!("focused", |_, ()| with(|w| Ok(w.query_filtered::<&Window, With<bevy::window::PrimaryWindow>>().iter(w).next().is_none_or(|x| x.focused))));
    f!("quality", |_, q: u8| with(|w| { let mut e = w.resource_mut::<EnvState>(); if e.quality != q { e.quality = q; e.dirty = true; } Ok(()) }));
    f!("window", |_, (full, vsync): (bool, bool)| with(|w| {
        // In the editor the window belongs to the editor.
        if w.contains_resource::<crate::studio::Studio>() { return Ok(()); }
        use bevy::window::{MonitorSelection, PresentMode, WindowMode};
        if let Some(mut x) = w.query_filtered::<&mut Window, With<bevy::window::PrimaryWindow>>().iter_mut(w).next() {
            let mode = if full { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed };
            if x.mode != mode { x.mode = mode; }
            let p = if vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
            if x.present_mode != p { x.present_mode = p; }
        }
        Ok(())
    }));
    f!("quit", |_, ()| with(|w| {
        if crate::studio::quit_game(w) { return Ok(()); }
        crate::logs::push("print", "the player chose to quit");
        w.write_message(AppExit::Success);
        Ok(())
    }));
    f!("time", |_, ()| with(|w| Ok(w.resource::<Time>().elapsed_secs_f64())));
    f!("timeScale", |_, s: f32| with(|w| { w.resource_mut::<Time<Virtual>>().set_relative_speed(s.clamp(0.0, 20.0)); Ok(()) }));
    f!("save", |_, (name, data): (String, LuaValue)| with(|w| {
        let v = plain_value(&data, "data")?;
        let p = save_path(w, &name)?;
        store(&p, &serde_json::to_vec_pretty(&v).unwrap()).map_err(|e| LuaError::runtime(format!("could not save \"{name}\": {e}")))
    }));
    f!("loadSave", |lua, name: String| with(|w| {
        let p = save_path(w, &name)?;
        match recall(&p) { Some(v) => lua_value(lua, &v), None => Ok(LuaNil) }
    }));
    f!("deleteSave", |_, name: String| with(|w| { let p = save_path(w, &name)?; let _ = std::fs::remove_file(p.with_extension("bak")); Ok(std::fs::remove_file(p).is_ok()) }));
    // Name and age in seconds of every save, newest first. Names with a leading _ are the engine's.
    f!("saves", |_, ()| with(|w| {
        let d = save_path(w, "x")?.parent().unwrap().to_path_buf();
        let mut l: Vec<(f64, String)> = std::fs::read_dir(d).into_iter().flatten().flatten().filter_map(|e| { let n = e.file_name().to_str()?.strip_suffix(".json").filter(|n| !n.starts_with('_'))?.to_string(); Some((e.metadata().ok()?.modified().ok()?.elapsed().map_or(0.0, |d| d.as_secs_f64()), n)) }).collect();
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        Ok(l.into_iter().map(|(t, n)| (n, t)).map(|(n, t)| vec![n, t.to_string()]).collect::<Vec<_>>())
    }));
    g.set("__engine", e)?;
    Ok(())
}

/// Materials as they were before a flash.
#[derive(Component)]
struct Flashed(Vec<(Mat, Vec3)>);

/// A script's value as JSON. Vectors stay vectors, and what cannot be saved is named.
fn plain_value(v: &LuaValue, at: &str) -> LuaResult<serde_json::Value> {
    use serde_json::{Map, Value, json};
    Ok(match v {
        LuaValue::Nil => Value::Null,
        LuaValue::Boolean(b) => json!(b),
        LuaValue::Integer(i) => json!(i),
        LuaValue::Number(n) if n.is_finite() => if n.fract() == 0.0 && n.abs() < 1e15 { json!(*n as i64) } else { json!(n) },
        LuaValue::Number(_) => return err(format!("save: {at} is not a finite number")),
        LuaValue::String(s) => json!(s.to_string_lossy()),
        LuaValue::Vector(p) => json!({"vec3": [p.x(), p.y(), p.z()]}),
        LuaValue::Table(t) => {
            if t.metatable().is_some() { return err(format!("save: {at} is an entity or another living thing. Save its name and values instead")); }
            if at.len() > 400 { return err(format!("save: {at} leads back to itself")); }
            let n = t.raw_len();
            let pairs: Vec<(LuaValue, LuaValue)> = t.pairs().collect::<LuaResult<_>>()?;
            if n > 0 && pairs.len() == n { return Ok(Value::Array((1..=n).map(|i| plain_value(&t.raw_get(i)?, &format!("{at}[{i}]"))).collect::<LuaResult<_>>()?)); }
            let mut m = Map::new();
            for (k, v) in pairs {
                let k = match &k { LuaValue::String(s) => s.to_string_lossy(), LuaValue::Integer(i) => format!("#{i}"), LuaValue::Number(i) => format!("#{i}"), _ => return err(format!("save: {at} has a key that is neither text nor a number")) };
                let v = plain_value(&v, &format!("{at}.{k}"))?;
                m.insert(k, v);
            }
            Value::Object(m)
        }
        v => return err(format!("save: {at} is a {}, which cannot be saved", v.type_name())),
    })
}

fn lua_value(lua: &Lua, v: &serde_json::Value) -> LuaResult<LuaValue> {
    use serde_json::Value;
    Ok(match v {
        Value::Null => LuaNil,
        Value::Array(a) => { let t = lua.create_table()?; for (i, x) in a.iter().enumerate() { t.raw_set(i + 1, lua_value(lua, x)?)?; } LuaValue::Table(t) }
        Value::Object(m) => {
            if let (1, Some(Value::Array(p))) = (m.len(), m.get("vec3")) { let f = |i: usize| p.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32; return V3(vec3(f(0), f(1), f(2))).into_lua(lua); }
            let t = lua.create_table()?;
            for (k, x) in m { match k.strip_prefix('#').and_then(|n| n.parse::<f64>().ok()) { Some(n) => t.raw_set(n, lua_value(lua, x)?)?, None => t.raw_set(k.as_str(), lua_value(lua, x)?)? } }
            LuaValue::Table(t)
        }
        v => lua.to_value(v)?,
    })
}

/// Written beside the old file first: whatever goes wrong meanwhile, one whole save remains.
fn store(p: &std::path::Path, b: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::create_dir_all(p.parent().unwrap())?;
    let new = p.with_extension("new");
    let mut f = std::fs::File::create(&new)?;
    f.write_all(b)?;
    f.sync_all()?;
    drop(f);
    if std::fs::read(p).is_ok_and(|b| serde_json::from_slice::<serde_json::Value>(&b).is_ok()) { std::fs::rename(p, p.with_extension("bak"))?; }
    std::fs::rename(new, p)
}

/// The save, or the one before it if it is damaged.
fn recall(p: &std::path::Path) -> Option<serde_json::Value> {
    let read = |p: &std::path::Path| std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok());
    if let Some(v) = read(p) { return Some(v); }
    let v = read(&p.with_extension("bak"));
    if v.is_some() { crate::logs::push("warn", format!("the save {} is damaged; the one before it was used", p.file_stem().unwrap_or_default().to_string_lossy())); }
    v
}

#[cfg(test)]
mod save_tests {
    #[test]
    fn a_damaged_save_falls_back_to_the_one_before() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("s/one.json");
        assert!(super::recall(&p).is_none());
        super::store(&p, b"{\"n\": 1}").unwrap();
        super::store(&p, b"{\"n\": 2}").unwrap();
        assert_eq!(super::recall(&p).unwrap()["n"], 2);
        std::fs::write(&p, b"{\"n\": 3").unwrap();
        assert_eq!(super::recall(&p).unwrap()["n"], 1);
        // The damaged one must not push out the good copy.
        super::store(&p, b"{\"n\": 4}").unwrap();
        assert_eq!(super::recall(&p).unwrap()["n"], 4);
        std::fs::write(&p, b"").unwrap();
        assert_eq!(super::recall(&p).unwrap()["n"], 1);
    }
}

fn save_path(w: &World, name: &str) -> LuaResult<std::path::PathBuf> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return err("save names use letters, digits, - and _");
    }
    let g = w.resource::<super::Game>();
    let dir = w.get_resource::<crate::app::Saves>().map_or_else(|| w.resource::<crate::app::Root>().0.join(".ultra/saves").join(&g.name), |s| s.0.clone());
    Ok(dir.join(format!("{name}.json")))
}

fn clip_for(w: &mut World, sk: &Arc<crate::anim::Skeleton>, name: &str) -> LuaResult<Arc<Clip>> {
    let key = (Arc::as_ptr(sk) as usize, name.to_string());
    if let Some(c) = w.resource::<Clips>().by_skeleton.get(&key) {
        return Ok(c.clone());
    }
    let def = super::load_value(w, "anims", name)?;
    let t = match def {
        LuaValue::Table(t) => t,
        LuaValue::Function(f) => super::reenter(w, || f.call::<LuaTable>(()))?,
        v => return err(format!("anims/{name}.luau must return a table, got {}", describe(&v))),
    };
    let c = Arc::new(super::reenter(w, || Clip::from_lua(name, t, sk))?);
    w.resource_mut::<Clips>().by_skeleton.insert(key, c.clone());
    Ok(c)
}

/// Hands the skeleton over to physics: a capsule per bone, joined where the bones meet.
fn ragdoll(w: &mut World, e: Entity, push: Vec3) -> LuaResult<()> {
    let Some(a) = w.get::<Animator>(e) else { return err("ragdoll needs a model with a skeleton") };
    if a.ragdoll.is_some() {
        return Ok(());
    }
    let (sk, joints) = (a.skel.clone(), a.joints.clone());
    let rest = sk.rest_model();
    let bit = w.resource_mut::<Layers>().bit("ragdoll")?;
    w.entity_mut(e).remove::<(RigidBody, Collider, Walker)>();
    let mut bodies: Vec<Option<Entity>> = vec![None; joints.len()];
    let mut out = Vec::new();
    for i in 0..joints.len() {
        let tip = rest[i].inverse().transform_point3(sk.tips[i]);
        let r = sk.radius[i];
        // Tiny bones such as fingers ride along with their parent.
        if tip.length() < 0.04 && sk.parents[i].is_some() {
            continue;
        }
        let (_, q, p) = world_tf(w, joints[i]).to_scale_rotation_translation();
        let col = if tip.length() > r { Collider::capsule_endpoints(r * 0.8, Vec3::ZERO, tip) } else { Collider::sphere(r) };
        let b = w.spawn((Owned, Transform { translation: p, rotation: q, scale: Vec3::ONE }, RigidBody::Dynamic, col, CollisionLayers::from_bits(bit, !bit), LinearDamping(0.1), AngularDamping(1.5), LinearVelocity(push * if i == 0 { 1.0 } else { 0.8 }))).id();
        let mut p = sk.parents[i];
        while let Some(k) = p.filter(|k| bodies[*k].is_none()) { p = sk.parents[k]; }
        if let Some(k) = p {
            let anchor = rest[k].inverse().transform_point3(rest[i].translation.into());
            w.spawn((Owned, SphericalJoint::new(bodies[k].unwrap(), b).with_local_anchor1(anchor).with_swing_limits(-0.9, 0.9).with_twist_limits(-0.4, 0.4), JointCollisionDisabled));
        }
        bodies[i] = Some(b);
        out.push((i, b));
    }
    w.get_mut::<Animator>(e).unwrap().ragdoll = Some(out);
    Ok(())
}
