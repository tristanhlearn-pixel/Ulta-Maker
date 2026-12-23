//! glTF import into the same representation as generated models, so LODs, materials, skinning and
//! animation layers all apply to imported assets too.
use crate::anim::{Clip, Clips, Skeleton};
use crate::mat::{Blend, MatSpec};
use crate::script::{assets::Assets_, opts::err};
use crate::tex::{self, TexSet};
use bevy::prelude::*;
use gltf::animation::util::ReadOutputs;
use mlua::prelude::*;
use std::path::Path;
use std::sync::Arc;
use ugeo::Geo;

pub struct Imported {
    pub nodes: Vec<(String, Option<usize>, Transform, Geo)>,
    pub skeleton: Option<Arc<Skeleton>>,
    pub clips: Vec<String>,
}

fn tf(n: &gltf::Node) -> Transform {
    let (t, r, s) = n.transform().decomposed();
    Transform { translation: t.into(), rotation: Quat::from_array(r), scale: s.into() }
}

pub fn import(world: &mut World, path: &Path, id: &str, scale: f32) -> LuaResult<Imported> {
    let (doc, buffers, images) = gltf::import(path).map_err(|e| LuaError::runtime(format!("{id}: {e}")))?;
    let mat_name = |m: &gltf::Material| format!("{id}#{}", m.name().map(String::from).unwrap_or_else(|| m.index().map_or("default".into(), |i| format!("mat{i}"))));
    for m in doc.materials() {
        let pbr = m.pbr_metallic_roughness();
        let px = |i: usize| -> (Vec<[u8; 4]>, u32, u32) {
            let d = &images[i];
            use gltf::image::Format::*;
            let v = match d.format {
                R8G8B8A8 => d.pixels.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect(),
                R8G8B8 => d.pixels.chunks_exact(3).map(|p| [p[0], p[1], p[2], 255]).collect(),
                R8 => d.pixels.iter().map(|p| [*p, *p, *p, 255]).collect(),
                R8G8 => d.pixels.chunks_exact(2).map(|p| [p[0], p[1], 0, 255]).collect(),
                _ => vec![[255, 0, 255, 255]; (d.width * d.height) as usize],
            };
            (v, d.width, d.height)
        };
        let mut set = TexSet::default();
        let mut add = |world: &mut World, i: usize, srgb: bool, f: &dyn Fn([u8; 4]) -> [u8; 4]| {
            let (p, w, h) = px(i);
            Some(world.resource_mut::<Assets<Image>>().add(tex::image(p.into_iter().map(f).collect(), w, h, srgb, false)))
        };
        if let Some(t) = pbr.base_color_texture() { set.albedo = add(world, t.texture().source().index(), true, &|p| p); }
        // Our maps keep height in the normal's alpha and occlusion in ORM's red.
        if let Some(t) = m.normal_texture() { set.normal = add(world, t.texture().source().index(), false, &|p| [p[0], 255 - p[1], p[2], 128]); }
        if let Some(t) = pbr.metallic_roughness_texture() {
            let same = m.occlusion_texture().is_some_and(|o| o.texture().source().index() == t.texture().source().index());
            set.orm = add(world, t.texture().source().index(), false, &|p| [if same { p[0] } else { 255 }, p[1], p[2], 255]);
        }
        if let Some(t) = m.emissive_texture() { set.emissive = add(world, t.texture().source().index(), true, &|p| p); }
        let spec = MatSpec {
            color: Vec4::from_array(pbr.base_color_factor()), rough: pbr.roughness_factor(), metal: pbr.metallic_factor(), normal: m.normal_texture().map_or(1.0, |n| n.scale()),
            emissive: Vec3::from_array(m.emissive_factor()) * m.emissive_strength().unwrap_or(1.0), double_sided: m.double_sided(),
            blend: match m.alpha_mode() { gltf::material::AlphaMode::Opaque => Blend::Opaque, gltf::material::AlphaMode::Mask => Blend::Clip, gltf::material::AlphaMode::Blend => Blend::Alpha },
            maps: set, ..default()
        };
        world.resource_mut::<Assets_>().inline.insert(mat_name(&m), spec);
    }

    // Skeleton: joints of the first skin, parents before children.
    let mut skeleton = None;
    let mut joint_of = std::collections::HashMap::new();
    let parents: std::collections::HashMap<usize, usize> = doc.nodes().flat_map(|n| n.children().map(move |c| (c.index(), n.index())).collect::<Vec<_>>()).collect();
    let mut to_model = bevy::math::Affine3A::IDENTITY;
    if let Some(skin) = doc.skins().next() {
        let joints: Vec<gltf::Node> = skin.joints().collect();
        let ibm: Vec<Mat4> = match skin.reader(|b| Some(&buffers[b.index()])).read_inverse_bind_matrices() { Some(m) => m.map(|m| Mat4::from_cols_array_2d(&m)).collect(), None => vec![Mat4::IDENTITY; joints.len()] };
        let is_joint: std::collections::HashSet<usize> = joints.iter().map(|j| j.index()).collect();
        let depth = |mut i: usize| { let mut d = 0; while let Some(p) = parents.get(&i) { i = *p; d += 1; } d };
        let mut order: Vec<usize> = (0..joints.len()).collect();
        order.sort_by_key(|i| depth(joints[*i].index()));
        let mut s = Skeleton { names: vec![], parents: vec![], rest: vec![], radius: vec![], tips: vec![], inverse_bind: vec![] };
        for i in order {
            let j = &joints[i];
            // Fold in any plain nodes sitting between this joint and its parent joint.
            let mut m = tf(j).compute_affine();
            let mut p = parents.get(&j.index()).copied();
            while let Some(k) = p.filter(|k| !is_joint.contains(k)) {
                m = tf(&doc.nodes().nth(k).unwrap()).compute_affine() * m;
                p = parents.get(&k).copied();
            }
            if p.is_none() && scale != 1.0 {
                m = bevy::math::Affine3A::from_scale(Vec3::splat(scale)) * m;
            }
            let (sc, r, t) = m.to_scale_rotation_translation();
            joint_of.insert(j.index(), s.names.len());
            s.names.push(j.name().map(String::from).unwrap_or(format!("joint{}", j.index())));
            s.parents.push(p.and_then(|p| joint_of.get(&p).copied()));
            s.rest.push(Transform { translation: t, rotation: r, scale: sc });
            s.radius.push(0.08 * scale);
            s.tips.push(Vec3::ZERO);
            s.inverse_bind.push(ibm[i]);
        }
        let g = s.rest_model();
        for i in 0..s.names.len() {
            s.tips[i] = (0..s.names.len()).find(|c| s.parents[*c] == Some(i)).map_or(g[i].translation.into(), |c| g[c].translation.into());
        }
        // Vertices are stored in whatever space the file was authored in: centimetres, Z up and so
        // on. Moving them by the root's own transform puts them in model space, where bounds and
        // colliders are right, and the opposite change to the bind matrices keeps the pose exact.
        let m = g[0] * bevy::math::Affine3A::from_mat4(s.inverse_bind[0]);
        if m.matrix3.determinant().abs() > 1e-12 {
            let inv = Mat4::from(m.inverse());
            s.inverse_bind.iter_mut().for_each(|b| *b *= inv);
            to_model = m;
        }
        skeleton = Some(Arc::new(s));
    }

    let mut nodes: Vec<(String, Option<usize>, Transform, Geo)> = vec![("root".into(), None, Transform::from_scale(Vec3::splat(scale)), Geo::new())];
    let Some(scene) = doc.default_scene().or_else(|| doc.scenes().next()) else { return err(format!("{id}: the file has no scene")) };
    let mut stack: Vec<(gltf::Node, usize)> = scene.nodes().map(|n| (n, 0)).collect();
    while let Some((n, parent)) = stack.pop() {
        if joint_of.contains_key(&n.index()) && n.mesh().is_none() {
            continue;
        }
        let mut geo = Geo::new();
        if let Some(mesh) = n.mesh() {
            for p in mesh.primitives().filter(|p| p.mode() == gltf::mesh::Mode::Triangles) {
                let r = p.reader(|b| Some(&buffers[b.index()]));
                let Some(pos) = r.read_positions() else { continue };
                let mut g = Geo { pos: pos.map(Vec3::from).collect(), ..default() };
                g.idx = r.read_indices().map_or((0..g.pos.len() as u32).collect(), |i| i.into_u32().collect());
                let has_normals = r.read_normals().is_some();
                if let Some(x) = r.read_normals() { g.nrm = x.map(Vec3::from).collect(); }
                if let Some(x) = r.read_tex_coords(0) { g.uv = x.into_f32().map(Vec2::from).collect(); }
                if let Some(x) = r.read_colors(0) { g.col = x.into_rgba_f32().map(Vec4::from).collect(); }
                if let (Some(j), Some(w), Some(sk)) = (r.read_joints(0), r.read_weights(0), &skeleton) {
                    let order: Vec<u16> = n.skin().or_else(|| doc.skins().next()).map(|s| s.joints().map(|j| joint_of.get(&j.index()).copied().unwrap_or(0) as u16).collect()).unwrap_or_default();
                    g.joints = j.into_u16().map(|j| j.map(|k| order.get(k as usize).copied().unwrap_or(0))).collect();
                    g.weights = w.into_f32().map(Vec4::from).collect();
                    g.bones = sk.names.clone();
                }
                g.fill_attributes();
                g.set_material(&mat_name(&p.material()));
                if !has_normals {
                    g.compute_normals(45.0);
                }
                geo.merge(&g);
            }
        }
        let i = nodes.len();
        let skinned = geo.is_skinned();
        if skinned { geo.transform(to_model); }
        // Skinned vertices are already in skeleton space.
        nodes.push((n.name().unwrap_or("node").into(), if skinned { None } else { Some(parent) }, if skinned { Transform::IDENTITY } else { tf(&n) }, geo));
        stack.extend(n.children().map(|c| (c, i)));
    }

    let mut clips = Vec::new();
    if let Some(sk) = &skeleton {
        for (k, a) in doc.animations().enumerate() {
            let name = a.name().map(String::from).unwrap_or(format!("anim{k}"));
            let len = a.channels().filter_map(|c| c.reader(|b| Some(&buffers[b.index()])).read_inputs()?.last()).fold(0.0f32, f32::max).max(1.0 / 30.0);
            let frames = (len * 30.0).ceil() as usize + 1;
            let mut data = Vec::new();
            for c in a.channels() {
                let Some(&bone) = joint_of.get(&c.target().node().index()) else { continue };
                let r = c.reader(|b| Some(&buffers[b.index()]));
                let (Some(t), Some(out)) = (r.read_inputs(), r.read_outputs()) else { continue };
                let t: Vec<f32> = t.collect();
                let cubic = c.sampler().interpolation() == gltf::animation::Interpolation::CubicSpline;
                let step = c.sampler().interpolation() == gltf::animation::Interpolation::Step;
                let at = |i: usize| {
                    let x = i as f32 / (frames - 1) as f32 * len;
                    let n = t.partition_point(|k| *k <= x).clamp(1, t.len().max(2) - 1).min(t.len() - 1);
                    let a = n.saturating_sub(1);
                    let f = if a == n || step { 0.0 } else { ((x - t[a]) / (t[n] - t[a]).max(1e-6)).clamp(0.0, 1.0) };
                    (a, n, f)
                };
                // Cubic data stores tangents around each value; the values alone at 30 fps are close enough.
                let pick = |i: usize| if cubic { i * 3 + 1 } else { i };
                let root = sk.parents[bone].is_none();
                let vecs = |v: Vec<Vec3>, k: f32| (0..frames).map(|i| { let (a, b, f) = at(i); v[pick(a)].lerp(v[pick(b)], f) * k }).collect::<Vec<_>>();
                match out {
                    ReadOutputs::Translations(v) => data.push((bone, Some(vecs(v.map(Vec3::from).collect(), if root { scale } else { 1.0 })), None, None)),
                    ReadOutputs::Scales(v) => data.push((bone, None, None, Some(vecs(v.map(Vec3::from).collect(), if root { scale } else { 1.0 })))),
                    ReadOutputs::Rotations(v) => { let v: Vec<Quat> = v.into_f32().map(Quat::from_array).collect(); data.push((bone, None, Some((0..frames).map(|i| { let (a, b, f) = at(i); v[pick(a)].slerp(v[pick(b)], f) }).collect()), None)) }
                    _ => {}
                }
            }
            let c = Arc::new(Clip::from_samples(name.clone(), len, frames, data, sk.names.len()));
            world.resource_mut::<Clips>().by_skeleton.insert((Arc::as_ptr(sk) as usize, name.clone()), c);
            clips.push(name);
        }
    }
    Ok(Imported { nodes, skeleton, clips })
}
