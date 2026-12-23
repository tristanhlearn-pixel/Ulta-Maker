//! Skeletal animation. Poses are evaluated in parallel, then written to joint entities that drive
//! GPU skinning. Bones are authored in model space with no rest rotation, so "rotate the thigh 30
//! degrees about X" means the same thing on every bone.
use crate::script::opts::*;
use bevy::math::Affine3A;
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;
use mlua::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use ugeo::{Geo, skin::BoneSeg};

#[derive(Debug, Clone)]
pub struct Skeleton {
    pub names: Vec<String>,
    pub parents: Vec<Option<usize>>,
    /// Local rest pose.
    pub rest: Vec<Transform>,
    pub radius: Vec<f32>,
    pub tips: Vec<Vec3>,
    pub inverse_bind: Vec<Mat4>,
}

impl Skeleton {
    pub fn index(&self, n: &str) -> Option<usize> {
        self.names.iter().position(|x| x == n)
    }

    pub fn find(&self, n: &str) -> LuaResult<usize> {
        self.index(n).ok_or_else(|| LuaError::runtime(unknown("skeleton", n, self.names.iter().map(|s| s.as_str()))))
    }

    pub fn rest_model(&self) -> Vec<Affine3A> {
        let mut m: Vec<Affine3A> = Vec::with_capacity(self.names.len());
        for (i, t) in self.rest.iter().enumerate() {
            let p = self.parents[i].map_or(Affine3A::IDENTITY, |p| m[p]);
            m.push(p * t.compute_affine());
        }
        m
    }

    /// `skeleton = { {name="hips", pos=vec3(0,1,0), radius=0.15}, {name="spine", parent="hips", ...} }`,
    /// or a function of the model's params returning that list.
    pub fn from_lua(lua: &Lua, what: &str, v: LuaValue, params: &LuaTable) -> LuaResult<Self> {
        let t = match v {
            LuaValue::Table(t) => t,
            LuaValue::Function(f) => f.call::<LuaTable>(params.clone())?,
            LuaValue::String(s) => {
                let name = s.to_string_lossy();
                let rigs: LuaTable = lua.globals().get::<LuaFunction>("require")?.call("rigs")?;
                match rigs.get::<Option<LuaFunction>>(name.as_str())? {
                    Some(f) => f.call(params.clone())?,
                    None => return err(unknown(&format!("{what} skeleton"), &name, rigs.pairs::<String, LuaValue>().filter_map(|p| p.ok()).map(|p| p.0).collect::<Vec<_>>().iter().map(|s| s.as_str()))),
                }
            }
            v => return err(format!("{what}: `skeleton` must be a list of bones, a rig name or a function, got {}", describe(&v))),
        };
        let mut s = Skeleton { names: vec![], parents: vec![], rest: vec![], radius: vec![], tips: vec![], inverse_bind: vec![] };
        let mut abs: Vec<Vec3> = Vec::new();
        for b in t.sequence_values::<LuaTable>() {
            let o = Opts::new(Some(b?), format!("{what} bone"));
            let name = o.s("name")?.ok_or_else(|| LuaError::runtime(format!("{what}: every bone needs a `name`")))?;
            let pos = o.v3("pos", Vec3::ZERO)?;
            let parent = match o.s("parent")? { Some(p) => Some(s.index(&p).ok_or_else(|| LuaError::runtime(format!("{what}: bone `{name}` has parent `{p}`, which must be listed before it")))?), None => None };
            s.radius.push(o.f("radius", 0.08)?);
            s.tips.push(o.v3("tip", Vec3::NAN)?);
            o.finish()?;
            s.rest.push(Transform::from_translation(pos - parent.map_or(Vec3::ZERO, |p| abs[p])));
            s.names.push(name);
            s.parents.push(parent);
            abs.push(pos);
        }
        if s.names.is_empty() {
            return err(format!("{what}: the skeleton has no bones"));
        }
        // A bone without a tip points at its children, or carries on in its parent's direction.
        for i in 0..s.names.len() {
            if s.tips[i].is_nan() {
                let kids: Vec<Vec3> = (0..s.names.len()).filter(|c| s.parents[*c] == Some(i)).map(|c| abs[c]).collect();
                s.tips[i] = if !kids.is_empty() { kids.iter().sum::<Vec3>() / kids.len() as f32 } else { abs[i] + s.parents[i].map_or(Vec3::ZERO, |p| (abs[i] - abs[p]) * 0.5) };
            }
        }
        s.inverse_bind = abs.iter().map(|p| Mat4::from_translation(-*p)).collect();
        Ok(s)
    }

    pub fn segments(&self) -> Vec<BoneSeg> {
        let m = self.rest_model();
        (0..self.names.len()).map(|i| BoneSeg { name: self.names[i].clone(), a: m[i].translation.into(), b: self.tips[i], radius: self.radius[i] }).collect()
    }

    pub fn check_bones(&self, what: &str, g: &Geo) -> LuaResult<()> {
        for b in &g.bones {
            if self.index(b).is_none() {
                return err(unknown(&format!("{what}: geometry bound to a missing bone"), b, self.names.iter().map(|s| s.as_str())));
            }
        }
        Ok(())
    }

    fn descendants(&self, root: usize) -> Vec<bool> {
        let mut m = vec![false; self.names.len()];
        for i in 0..m.len() {
            m[i] = i == root || self.parents[i].is_some_and(|p| m[p]);
        }
        m
    }
}

#[derive(Clone, Default, Debug)]
struct Channel {
    pos: Option<Vec<Vec3>>,
    rot: Option<Vec<Quat>>,
    scale: Option<Vec<Vec3>>,
}

/// Animation baked to evenly spaced frames, in absolute local transforms for one skeleton.
#[derive(Debug)]
pub struct Clip {
    pub name: String,
    pub len: f32,
    pub looped: bool,
    frames: usize,
    channels: Vec<Channel>,
    pub events: Vec<(f32, String)>,
}

fn ease(k: &str, t: f32) -> LuaResult<f32> {
    Ok(match k {
        "linear" => t,
        "smooth" => t * t * (3.0 - 2.0 * t),
        "step" => 0.0,
        "in" => t * t * t,
        "out" => 1.0 - (1.0 - t).powi(3),
        "back" => { let c = 1.70158; 1.0 + (c + 1.0) * (t - 1.0).powi(3) + c * (t - 1.0).powi(2) }
        _ => return err(unknown("easing", k, ["linear", "smooth", "step", "in", "out", "back"].into_iter())),
    })
}

impl Clip {
    /// Sources: `tracks` of keyframes, a `pose(time, phase)` function, or both.
    /// Rotations are degrees and positions are offsets, both relative to the rest pose.
    pub fn from_lua(name: &str, t: LuaTable, sk: &Skeleton) -> LuaResult<Self> {
        let what = format!("anims/{name}");
        let o = Opts::new(Some(t), what.as_str());
        let len = o.f("length", 1.0)?.max(1.0 / 60.0);
        let fps = o.f("fps", 30.0)?.clamp(1.0, 240.0);
        let looped = o.flag("loop", true)?;
        let frames = (len * fps).ceil() as usize + 1;
        let mut ch = vec![Channel::default(); sk.names.len()];
        let at = |i: usize| i as f32 / (frames - 1) as f32 * len;
        let split = |k: &str| -> LuaResult<(usize, u8)> {
            let (b, c) = k.rsplit_once('.').unwrap_or((k, "rot"));
            let c = match c { "rot" => 0, "pos" => 1, "scale" => 2, x => return err(format!("{what}: `{k}`: a track is \"bone.rot\", \"bone.pos\" or \"bone.scale\", got .{x}")) };
            Ok((sk.find(b).map_err(|e| LuaError::runtime(format!("{what}: {}", plain(&e))))?, c))
        };
        let mut put = |bone: usize, c: u8, i: usize, v: Vec3| {
            let r = sk.rest[bone];
            match c {
                0 => ch[bone].rot.get_or_insert_with(|| vec![r.rotation; frames])[i] = r.rotation * euler(v),
                1 => ch[bone].pos.get_or_insert_with(|| vec![r.translation; frames])[i] = r.translation + v,
                _ => ch[bone].scale.get_or_insert_with(|| vec![r.scale; frames])[i] = r.scale * v,
            }
        };
        if let Some(tr) = o.get::<LuaTable>("tracks")? {
            for p in tr.pairs::<String, LuaTable>() {
                let (k, keys) = p?;
                let (bone, c) = split(&k)?;
                let mut list: Vec<(f32, Vec3, String)> = Vec::new();
                for key in keys.sequence_values::<LuaTable>() {
                    let key = key?;
                    list.push((key.get(1)?, key.get::<V3>(2).map_err(|e| LuaError::runtime(format!("{what}: track `{k}`: a key is {{time, vec3(...), \"ease\"}}: {}", plain(&e))))?.0, key.get::<Option<String>>(3)?.unwrap_or("smooth".into())));
                }
                if list.is_empty() {
                    continue;
                }
                list.sort_by(|a, b| a.0.total_cmp(&b.0));
                for i in 0..frames {
                    let t = at(i);
                    let n = list.partition_point(|k| k.0 <= t);
                    let v = if n == 0 {
                        list[0].1
                    } else if n == list.len() {
                        list[n - 1].1
                    } else {
                        let (a, b) = (&list[n - 1], &list[n]);
                        // The easing on a key shapes the move toward it.
                        a.1.lerp(b.1, ease(&b.2, (t - a.0) / (b.0 - a.0).max(1e-6))?)
                    };
                    put(bone, c, i, v);
                }
            }
        }
        if let Some(f) = o.get::<LuaFunction>("pose")? {
            for i in 0..frames {
                let t = at(i);
                let pose: LuaTable = f.call((t, t / len))?;
                for p in pose.pairs::<String, V3>() {
                    let (k, v) = p?;
                    let (bone, c) = split(&k)?;
                    put(bone, c, i, v.0);
                }
            }
        }
        let mut events: Vec<(f32, String)> = match o.get::<LuaTable>("events")? { Some(t) => t.sequence_values::<LuaTable>().map(|e| { let e = e?; Ok((e.get(1)?, e.get(2)?)) }).collect::<LuaResult<_>>()?, None => vec![] };
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        o.finish()?;
        Ok(Clip { name: name.into(), len, looped, frames, channels: ch, events })
    }

    /// From sampled absolute channels, used by the glTF importer.
    pub fn from_samples(name: String, len: f32, frames: usize, data: Vec<(usize, Option<Vec<Vec3>>, Option<Vec<Quat>>, Option<Vec<Vec3>>)>, bones: usize) -> Self {
        let mut channels = vec![Channel::default(); bones];
        for (b, p, r, s) in data {
            channels[b] = Channel { pos: p.or(channels[b].pos.take()), rot: r.or(channels[b].rot.take()), scale: s.or(channels[b].scale.take()) };
        }
        Clip { name, len, looped: true, frames, channels, events: vec![] }
    }

    fn sample(&self, time: f32, bone: usize, rest: &Transform) -> Option<Transform> {
        let c = &self.channels[bone];
        if c.pos.is_none() && c.rot.is_none() && c.scale.is_none() {
            return None;
        }
        let x = (time / self.len).clamp(0.0, 1.0) * (self.frames - 1) as f32;
        let i = (x as usize).min(self.frames.saturating_sub(2));
        let f = x - i as f32;
        Some(Transform {
            translation: c.pos.as_ref().map_or(rest.translation, |v| v[i].lerp(v[i + 1], f)),
            rotation: c.rot.as_ref().map_or(rest.rotation, |v| v[i].slerp(v[i + 1], f)),
            scale: c.scale.as_ref().map_or(rest.scale, |v| v[i].lerp(v[i + 1], f)),
        })
    }
}

struct Active {
    clip: Arc<Clip>,
    time: f32,
    speed: f32,
    weight: f32,
    target: f32,
    /// Weight change per second.
    fade: f32,
    looped: bool,
    done: bool,
}

pub struct Layer {
    name: String,
    actives: Vec<Active>,
    mask: Option<Vec<bool>>,
    weight: f32,
    target: f32,
    fade: f32,
    additive: bool,
}

pub enum Ik {
    /// Two-bone reach: the end bone goes to the target, the middle joint bends toward the pole.
    Reach { end: usize, target: Vec3, pole: Option<Vec3>, weight: f32, rot: Option<Quat> },
    /// Turns a bone so its forward axis points at the target, within a limit.
    Look { bone: usize, target: Vec3, weight: f32, limit: f32 },
}

#[derive(Component)]
pub struct Animator {
    pub skel: Arc<Skeleton>,
    pub joints: Vec<Entity>,
    layers: Vec<Layer>,
    pub ik: HashMap<String, Ik>,
    /// Extra rotation per bone, applied after clips.
    pub offsets: HashMap<usize, Quat>,
    pub events: Vec<String>,
    pub speed: f32,
    pub ragdoll: Option<Vec<(usize, Entity)>>,
    root_from_world: Affine3A,
    /// This frame's result, computed in parallel and written out serially.
    pose: Vec<Transform>,
}

#[derive(Clone, Debug)]
pub struct Play {
    pub layer: String,
    pub fade: f32,
    pub speed: f32,
    pub weight: f32,
    pub looped: Option<bool>,
    pub restart: bool,
    pub mask: Vec<String>,
    pub additive: bool,
    pub start: f32,
    /// Keep the other clips on the layer (for weighted blends).
    pub blend: bool,
}

impl Animator {
    pub fn new(skel: Arc<Skeleton>, joints: Vec<Entity>) -> Self {
        Animator { skel, joints, layers: vec![], ik: HashMap::new(), offsets: HashMap::new(), events: vec![], speed: 1.0, ragdoll: None, root_from_world: Affine3A::IDENTITY, pose: vec![] }
    }

    pub fn play(&mut self, clip: Arc<Clip>, p: &Play) -> LuaResult<()> {
        let mask = if p.mask.is_empty() { None } else {
            let mut m = vec![false; self.skel.names.len()];
            for b in &p.mask {
                self.skel.descendants(self.skel.find(b)?).iter().zip(m.iter_mut()).for_each(|(d, m)| *m |= d);
            }
            Some(m)
        };
        let i = match self.layers.iter().position(|l| l.name == p.layer) {
            Some(i) => i,
            None => {
                let base = p.layer == "base";
                let l = Layer { name: p.layer.clone(), actives: vec![], mask: None, weight: if base || p.fade <= 0.0 { 1.0 } else { 0.0 }, target: 1.0, fade: 0.0, additive: false };
                self.layers.insert(if base { 0 } else { self.layers.len() }, l);
                if base { 0 } else { self.layers.len() - 1 }
            }
        };
        let l = &mut self.layers[i];
        if mask.is_some() {
            l.mask = mask;
        }
        l.additive = p.additive;
        l.target = 1.0;
        l.fade = 1.0 / p.fade.max(1e-4);
        let rate = 1.0 / p.fade.max(1e-4);
        // Blended clips stay in step: match the phase of whatever is already moving.
        let phase = if p.blend { l.actives.iter().find(|a| a.weight > 0.0).map(|a| a.time / a.clip.len) } else { None };
        if !p.blend {
            for a in &mut l.actives {
                if a.clip.name != clip.name || p.restart {
                    a.target = 0.0;
                    a.fade = rate;
                }
            }
        }
        if let Some(a) = l.actives.iter_mut().find(|a| a.clip.name == clip.name && !(p.restart && a.weight > 0.0)) {
            a.target = p.weight;
            a.speed = p.speed;
            a.fade = rate;
            if a.done { a.time = p.start; a.done = false; }
            return Ok(());
        }
        let instant = p.fade <= 0.0 || l.actives.is_empty() && l.name == "base";
        let looped = p.looped.unwrap_or(clip.looped);
        l.actives.push(Active { time: phase.map_or(p.start, |f| f * clip.len), clip, speed: p.speed, weight: if instant { p.weight } else { 0.0 }, target: p.weight, fade: rate, looped, done: false });
        Ok(())
    }

    pub fn stop(&mut self, layer: &str, fade: f32) {
        if let Some(l) = self.layers.iter_mut().find(|l| l.name == layer) {
            l.target = 0.0;
            l.fade = 1.0 / fade.max(1e-4);
        }
    }

    pub fn clip_len(&self, name: &str) -> Option<f32> {
        self.layers.iter().flat_map(|l| &l.actives).find(|a| a.clip.name == name).map(|a| a.clip.len)
    }

    /// Clip, normalised time and weight of everything playing, for scripts and debugging.
    pub fn playing(&self) -> Vec<(String, String, f32, f32)> {
        self.layers.iter().flat_map(|l| l.actives.iter().filter(|a| a.weight > 0.0).map(|a| (l.name.clone(), a.clip.name.clone(), a.time / a.clip.len, a.weight * l.weight))).collect()
    }

    fn evaluate(&mut self, dt: f32) -> Vec<Transform> {
        // Playing backwards or paused changes the clips only; fades always run forward.
        let (real, dt) = (dt, dt * self.speed);
        let sk = self.skel.clone();
        let mut pose = sk.rest.clone();
        for l in &mut self.layers {
            l.weight = approach(l.weight, l.target, l.fade * real);
            for a in &mut l.actives {
                a.weight = approach(a.weight, a.target, a.fade * real);
                let (t0, step) = (a.time, dt * a.speed);
                a.time += step;
                let mut wrapped = false;
                if a.looped {
                    if a.time >= a.clip.len || a.time < 0.0 { wrapped = true; a.time = a.time.rem_euclid(a.clip.len); }
                } else if a.time >= a.clip.len {
                    a.time = a.clip.len;
                    if !a.done && a.target > 0.0 { a.done = true; self.events.push(format!("end:{}", a.clip.name)); }
                } else if a.time < 0.0 {
                    a.time = 0.0;
                }
                if a.weight > 0.3 && step < 0.0 {
                    for (t, e) in &a.clip.events {
                        if (*t < t0 && *t >= a.time) || (wrapped && (*t < t0 || *t >= a.time)) { self.events.push(e.clone()); }
                    }
                }
                if a.weight > 0.3 && step > 0.0 {
                    for (t, e) in &a.clip.events {
                        if (*t > t0 && *t <= a.time) || (wrapped && (*t > t0 || *t <= a.time)) || (t0 == 0.0 && *t == 0.0) { self.events.push(e.clone()); }
                    }
                }
            }
            l.actives.retain(|a| a.weight > 0.0 || a.target > 0.0);
            if l.weight <= 0.0 && l.target <= 0.0 {
                l.actives.clear();
            }
            if l.actives.is_empty() || l.weight <= 0.0 {
                continue;
            }
            for (b, out) in pose.iter_mut().enumerate() {
                if l.mask.as_ref().is_some_and(|m| !m[b]) {
                    continue;
                }
                let mut acc: Option<(Transform, f32)> = None;
                for a in l.actives.iter().filter(|a| a.weight > 0.0) {
                    let s = a.clip.sample(a.time, b, &sk.rest[b]).unwrap_or(sk.rest[b]);
                    acc = Some(match acc {
                        None => (s, a.weight),
                        Some((p, w)) => { let k = a.weight / (w + a.weight); (mix(&p, &s, k), w + a.weight) }
                    });
                }
                let Some((s, w)) = acc else { continue };
                let k = l.weight * w.min(1.0);
                if l.additive {
                    let r = &sk.rest[b];
                    out.rotation *= Quat::IDENTITY.slerp(r.rotation.inverse() * s.rotation, k);
                    out.translation += (s.translation - r.translation) * k;
                } else {
                    *out = mix(out, &s, k);
                }
            }
        }
        for (b, q) in &self.offsets {
            pose[*b].rotation *= *q;
        }
        if !self.ik.is_empty() {
            self.solve_ik(&mut pose);
        }
        pose
    }

    fn solve_ik(&self, pose: &mut [Transform]) {
        let sk = &self.skel;
        let global = |pose: &[Transform], mut b: usize| {
            let mut m = pose[b].compute_affine();
            while let Some(p) = sk.parents[b] {
                m = pose[p].compute_affine() * m;
                b = p;
            }
            m
        };
        let mut keys: Vec<&String> = self.ik.keys().collect();
        keys.sort();
        for k in keys {
            match &self.ik[k] {
                Ik::Reach { end, target, pole, weight, rot } => {
                    let Some(mid) = sk.parents[*end] else { continue };
                    let Some(top) = sk.parents[mid] else { continue };
                    let (a, b, c) = (global(pose, top), global(pose, mid), global(pose, *end));
                    let (pa, pb, pc) = (Vec3::from(a.translation), Vec3::from(b.translation), Vec3::from(c.translation));
                    let goal = pc.lerp(self.root_from_world.transform_point3(*target), *weight);
                    let (l1, l2) = (pa.distance(pb), pb.distance(pc));
                    let to = goal - pa;
                    let d = to.length().clamp((l1 - l2).abs() + 1e-4, l1 + l2 - 1e-4);
                    let dir = to.normalize_or(Vec3::NEG_Y);
                    let hint = pole.map(|p| self.root_from_world.transform_point3(p) - pa).unwrap_or(pb - pa);
                    let bend = (hint - dir * hint.dot(dir)).normalize_or(dir.any_orthonormal_vector());
                    let cos = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
                    let knee = pa + dir * (l1 * cos) + bend * (l1 * (1.0 - cos * cos).sqrt());
                    let turn = |pose: &mut [Transform], bone: usize, from: Vec3, to: Vec3| {
                        let g = global(pose, bone);
                        let q = Quat::from_rotation_arc(from.normalize_or(Vec3::Y), to.normalize_or(Vec3::Y));
                        let gr = Quat::from_mat3a(&g.matrix3.into());
                        let pr = sk.parents[bone].map_or(Quat::IDENTITY, |p| Quat::from_mat3a(&global(pose, p).matrix3.into()));
                        pose[bone].rotation = (pr.inverse() * q * gr).normalize();
                    };
                    turn(pose, top, pb - pa, knee - pa);
                    let (nb, nc) = (Vec3::from(global(pose, mid).translation), Vec3::from(global(pose, *end).translation));
                    turn(pose, mid, nc - nb, pa + dir * d - nb);
                    if let Some(q) = rot {
                        let want = Quat::from_mat3a(&self.root_from_world.matrix3.into()) * *q;
                        let pr = Quat::from_mat3a(&global(pose, mid).matrix3.into());
                        pose[*end].rotation = pose[*end].rotation.slerp((pr.inverse() * want).normalize(), *weight);
                    }
                }
                Ik::Look { bone, target, weight, limit } => {
                    let g = global(pose, *bone);
                    let to = (self.root_from_world.transform_point3(*target) - Vec3::from(g.translation)).normalize_or(Vec3::NEG_Z);
                    let gr = Quat::from_mat3a(&g.matrix3.into());
                    let q = Quat::from_rotation_arc((gr * Vec3::NEG_Z).normalize(), to);
                    let (axis, angle) = q.to_axis_angle();
                    let q = Quat::from_axis_angle(axis, angle.min(limit.to_radians()) * weight);
                    let pr = sk.parents[*bone].map_or(Quat::IDENTITY, |p| Quat::from_mat3a(&global(pose, p).matrix3.into()));
                    pose[*bone].rotation = (pr.inverse() * q * gr).normalize();
                }
            }
        }
    }
}

fn approach(x: f32, to: f32, step: f32) -> f32 {
    if x < to { (x + step).min(to) } else { (x - step).max(to) }
}

fn mix(a: &Transform, b: &Transform, t: f32) -> Transform {
    Transform { translation: a.translation.lerp(b.translation, t), rotation: a.rotation.slerp(b.rotation, t), scale: a.scale.lerp(b.scale, t) }
}

/// Everything loaded so far, per skeleton.
#[derive(Resource, Default)]
pub struct Clips {
    pub by_skeleton: HashMap<(usize, String), Arc<Clip>>,
    /// Clips that came with an imported file, by `file#name`.
    pub imported: HashMap<String, Arc<Clip>>,
    pub binds: HashMap<usize, Handle<SkinnedMeshInverseBindposes>>,
}

pub fn animate(time: Res<Time>, mut q: Query<(Entity, &mut Animator, &GlobalTransform)>, mut tf: Query<&mut Transform>, globals: Query<&GlobalTransform, Without<Animator>>) {
    let dt = time.delta_secs();
    q.par_iter_mut().for_each(|(_, mut a, g)| {
        if a.ragdoll.is_some() {
            return;
        }
        a.root_from_world = g.affine().inverse();
        a.pose = a.evaluate(dt);
    });
    for (_, mut a, root) in &mut q {
        if let Some(r) = &a.ragdoll {
            // Bodies lead, joints follow.
            let inv = root.affine().inverse();
            let sk = a.skel.clone();
            let mut model = sk.rest_model();
            let map: HashMap<usize, Affine3A> = r.iter().filter_map(|(b, e)| globals.get(*e).ok().map(|g| (*b, inv * g.affine()))).collect();
            for b in 0..model.len() {
                let parent = sk.parents[b].map_or(Affine3A::IDENTITY, |p| model[p]);
                model[b] = map.get(&b).copied().unwrap_or(parent * sk.rest[b].compute_affine());
                if let Ok(mut t) = tf.get_mut(a.joints[b]) {
                    let l = parent.inverse() * model[b];
                    let (_, rot, tr) = l.to_scale_rotation_translation();
                    t.rotation = rot;
                    t.translation = tr;
                }
            }
            continue;
        }
        let pose = std::mem::take(&mut a.pose);
        for (j, p) in a.joints.iter().zip(pose) {
            if let Ok(mut t) = tf.get_mut(*j) {
                *t = p;
            }
        }
    }
}
