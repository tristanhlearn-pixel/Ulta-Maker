//! FBX and OBJ import, into the same representation as everything else: skinned characters with their
//! clips, props, and the materials and textures that come with them.
use crate::anim::{Clip, Clips, Skeleton};
use crate::gltf_in::Imported;
use crate::mat::MatSpec;
use crate::script::{assets::Assets_, opts::err};
use crate::tex::{self, TexSet};
use bevy::math::Affine3A;
use bevy::prelude::*;
use mlua::prelude::*;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use ufbx::{BakeOpts, CoordinateAxes, LoadOpts, MaterialMap, SpaceConversion};
use ugeo::Geo;

fn v3(v: ufbx::Vec3) -> Vec3 {
    vec3(v.x as f32, v.y as f32, v.z as f32)
}
fn q4(q: ufbx::Quat) -> Quat {
    Quat::from_xyzw(q.x as f32, q.y as f32, q.z as f32, q.w as f32).normalize()
}
fn m4(m: &ufbx::Matrix) -> Affine3A {
    let c = |x: f64, y: f64, z: f64| vec3(x as f32, y as f32, z as f32);
    Affine3A::from_mat3_translation(Mat3::from_cols(c(m.m00, m.m10, m.m20), c(m.m01, m.m11, m.m21), c(m.m02, m.m12, m.m22)), c(m.m03, m.m13, m.m23))
}
fn t4(t: &ufbx::Transform) -> Affine3A {
    Affine3A::from_scale_rotation_translation(v3(t.scale), q4(t.rotation), v3(t.translation))
}
fn parts(m: Affine3A) -> Transform {
    let (s, r, t) = m.to_scale_rotation_translation();
    Transform { translation: t, rotation: r, scale: s }
}

/// A picture inside the file, or beside it.
fn picture(map: &MaterialMap, dir: &Path) -> Option<image::RgbaImage> {
    let t = map.texture.as_ref()?;
    let t = t.file_textures.first().map_or(&**t, |f| &**f);
    if !t.content.is_empty() { return image::load_from_memory(&t.content).ok().map(|i| i.to_rgba8()); }
    // Paths in these files are from the author's own computer; the name is what can be trusted.
    let name = t.filename.replace('\\', "/");
    let name = name.rsplit('/').next()?.to_string();
    [dir.join(&name), dir.join("textures").join(&name)].iter().find_map(|f| std::fs::read(f).ok()).and_then(|b| image::load_from_memory(&b).ok()).map(|i| i.to_rgba8())
}

pub fn import(world: &mut World, path: &Path, id: &str, scale: f32) -> LuaResult<Imported> {
    let opts = LoadOpts { target_axes: CoordinateAxes::right_handed_y_up(), target_unit_meters: if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("obj")) { 0.0 } else { 1.0 }, space_conversion: SpaceConversion::ModifyGeometry, generate_missing_normals: true, load_external_files: true, ignore_missing_external_files: true, clean_skin_weights: true, ..default() };
    let scene = ufbx::load_file(&path.to_string_lossy(), opts).map_err(|e| LuaError::runtime(format!("{id}: {}", e.description)))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    let grow = Affine3A::from_scale(Vec3::splat(scale));
    let mat_name = |m: Option<&ufbx::Material>| format!("{id}#{}", m.map_or("default".into(), |m| if m.element.name.is_empty() { format!("mat{}", m.element.typed_id) } else { m.element.name.to_string() }));
    world.resource_mut::<Assets_>().inline.insert(mat_name(None), MatSpec { color: vec4(0.7, 0.7, 0.7, 1.0), ..default() });
    for m in &scene.materials {
        let p = &m.pbr;
        let mut set = TexSet::default();
        let mut add = |i: image::RgbaImage, srgb: bool, f: &dyn Fn([u8; 4]) -> [u8; 4]| { let (w, h) = i.dimensions(); world.resource_mut::<Assets<Image>>().add(tex::image(i.pixels().map(|p| f(p.0)).collect(), w, h, srgb, false)) };
        if let Some(i) = picture(&p.base_color, dir) { set.average = tex::mean(&i.pixels().map(|p| p.0).collect::<Vec<_>>()); set.albedo = Some(add(i, true, &|p| p)); }
        if let Some(i) = picture(&p.normal_map, dir) { set.normal = Some(add(i, false, &|p| [p[0], 255 - p[1], p[2], 128])); }
        // Roughness and metalness come as pictures of their own; ours share one.
        let (r, k) = (picture(&p.roughness, dir), picture(&p.metalness, dir));
        if let Some(size) = r.as_ref().or(k.as_ref()).map(|i| i.dimensions()) {
            let at = |i: &Option<image::RgbaImage>, x: u32, y: u32, d: u8| i.as_ref().map_or(d, |i| i.get_pixel(x * i.width() / size.0, y * i.height() / size.1).0[0]);
            let i = image::RgbaImage::from_fn(size.0, size.1, |x, y| image::Rgba([255, at(&r, x, y, 255), at(&k, x, y, 255), 255]));
            set.orm = Some(add(i, false, &|p| p));
        }
        if let Some(i) = picture(&p.emission_color, dir) { set.emissive = Some(add(i, true, &|p| p)); }
        let num = |m: &MaterialMap, d: f32| if m.has_value { m.value_vec4.x as f32 } else { d };
        let col = |m: &MaterialMap, d: Vec3| if m.has_value { vec3(m.value_vec4.x as f32, m.value_vec4.y as f32, m.value_vec4.z as f32) } else { d };
        let base = if set.albedo.is_some() { Vec3::ONE } else { col(&p.base_color, Vec3::splat(0.7)) * num(&p.base_factor, 1.0) };
        let spec = MatSpec { color: base.extend(1.0), rough: if r.is_some() { 1.0 } else { num(&p.roughness, 0.6).clamp(0.05, 1.0) }, metal: if k.is_some() { 1.0 } else { num(&p.metalness, 0.0).clamp(0.0, 1.0) }, emissive: col(&p.emission_color, Vec3::ZERO) * num(&p.emission_factor, 1.0), maps: set, ..default() };
        world.resource_mut::<Assets_>().inline.insert(mat_name(Some(m)), spec);
    }

    // The bones that move something, and all bones above them, parents first.
    let mut joint_of: HashMap<u32, usize> = HashMap::new();
    let mut need: Vec<&ufbx::Node> = Vec::new();
    for c in &scene.skin_clusters { let mut n = c.bone_node.as_deref(); while let Some(b) = n.filter(|b| !b.is_root && b.mesh.is_none()) { if need.iter().any(|x| x.element.typed_id == b.element.typed_id) { break; } need.push(b); n = b.parent.as_deref(); } }
    // A file with only an animation has bones but nothing to move.
    if need.is_empty() && scene.meshes.is_empty() { need.extend(scene.nodes.iter().map(|n| &**n).filter(|n| n.bone.is_some())); }
    need.sort_by_key(|n| (n.node_depth, n.element.typed_id));
    let mut skeleton = None;
    if !need.is_empty() {
        let mut s = Skeleton { names: vec![], parents: vec![], rest: vec![], radius: vec![], tips: vec![], inverse_bind: vec![] };
        let mut at: Vec<Affine3A> = Vec::new();
        for n in &need {
            let w = grow * m4(&n.node_to_world);
            let parent = n.parent.as_deref().and_then(|p| joint_of.get(&p.element.typed_id).copied());
            joint_of.insert(n.element.typed_id, s.names.len());
            // Mixamo and others put a name of their own before each bone's.
            s.names.push(n.element.name.rsplit(':').next().unwrap_or_default().to_string());
            s.parents.push(parent);
            s.rest.push(parts(parent.map_or(w, |p| at[p].inverse() * w)));
            s.radius.push(0.08 * scale);
            s.tips.push(w.translation.into());
            s.inverse_bind.push(Mat4::from(w.inverse()));
            at.push(w);
        }
        for i in 0..s.names.len() { if let Some(c) = (0..s.names.len()).find(|c| s.parents[*c] == Some(i)) { s.tips[i] = at[c].translation.into(); } }
        // Where a mesh was bound differs from where the bones rest now.
        for c in &scene.skin_clusters {
            let Some(j) = c.bone_node.as_ref().and_then(|b| joint_of.get(&b.element.typed_id)) else { continue };
            s.inverse_bind[*j] = Mat4::from((grow * m4(&c.bind_to_world)).inverse());
        }
        skeleton = Some(Arc::new(s));
    }

    let mut nodes: Vec<(String, Option<usize>, Transform, Geo)> = vec![("root".into(), None, Transform::IDENTITY, Geo::new())];
    let mut tris = Vec::new();
    for n in &scene.nodes {
        let Some(mesh) = &n.mesh else { continue };
        let skin = mesh.skin_deformers.first().filter(|_| skeleton.is_some());
        // Skinned points go where they were bound; others keep the node's place.
        let own = m4(&n.geometry_to_node);
        let to = if let Some(s) = skin { s.clusters.first().map_or(grow * m4(&n.geometry_to_world), |c| grow * m4(&c.bind_to_world) * m4(&c.geometry_to_bone)) } else { own };
        let turn = Mat3::from(to.matrix3).inverse().transpose();
        let mut geos: Vec<(Geo, HashMap<(u32, u32, u32), u32>)> = (0..mesh.materials.len().max(1)).map(|_| default()).collect();
        tris.resize(mesh.max_face_triangles.max(1) * 3, 0u32);
        for (f, face) in mesh.faces.iter().enumerate() {
            let k = mesh.face_material.get(f).map_or(0, |m| *m as usize).min(geos.len() - 1);
            let (g, seen) = &mut geos[k];
            let count = ufbx::triangulate_face(&mut tris, mesh, *face) as usize * 3;
            for i in &tris[..count] {
                let i = *i as usize;
                let (p, q) = (mesh.vertex_position.indices[i], if mesh.vertex_normal.exists { mesh.vertex_normal.indices[i] } else { 0 });
                let u = if mesh.vertex_uv.exists { mesh.vertex_uv.indices[i] } else { 0 };
                let id = *seen.entry((p, q, u)).or_insert_with(|| {
                    g.pos.push(to.transform_point3(v3(mesh.vertex_position.values[p as usize])));
                    if mesh.vertex_normal.exists { g.nrm.push((turn * v3(mesh.vertex_normal.values[q as usize])).normalize_or(Vec3::Y)); }
                    if mesh.vertex_uv.exists { let t = mesh.vertex_uv.values[u as usize]; g.uv.push(vec2(t.x as f32, 1.0 - t.y as f32)); }
                    if mesh.vertex_color.exists { let c = mesh.vertex_color.values[mesh.vertex_color.indices[i] as usize]; g.col.push(vec4(c.x as f32, c.y as f32, c.z as f32, c.w as f32)); }
                    if let Some(s) = skin {
                        // The four that matter most; files may hold more.
                        let v = s.vertices[mesh.vertex_indices[i] as usize];
                        let mut w: Vec<(f32, u16)> = s.weights.as_ref()[v.weight_begin as usize..(v.weight_begin + v.num_weights) as usize].iter().filter_map(|w| Some((w.weight as f32, *joint_of.get(&s.clusters[w.cluster_index as usize].bone_node.as_ref()?.element.typed_id)? as u16))).collect();
                        w.sort_by(|a, b| b.0.total_cmp(&a.0));
                        w.resize(4, (0.0, 0));
                        let all = w.iter().map(|w| w.0).sum::<f32>();
                        g.joints.push([w[0].1, w[1].1, w[2].1, w[3].1]);
                        g.weights.push(if all > 0.0 { vec4(w[0].0, w[1].0, w[2].0, w[3].0) / all } else { Vec4::X });
                    }
                    g.pos.len() as u32 - 1
                });
                g.idx.push(id);
            }
        }
        let mut geo = Geo::new();
        for (k, (mut g, _)) in geos.into_iter().enumerate() {
            if g.idx.is_empty() { continue; }
            if let (Some(_), Some(s)) = (skin, &skeleton) { g.bones = s.names.clone(); }
            let bare = g.nrm.is_empty();
            g.fill_attributes();
            g.set_material(&mat_name(mesh.materials.get(k).map(|m| &**m)));
            if bare { g.compute_normals(45.0); }
            geo.merge(&g);
        }
        if geo.idx.is_empty() { continue; }
        // A mirrored node turns every triangle inside out.
        if to.matrix3.determinant() < 0.0 { for t in geo.idx.chunks_exact_mut(3) { t.swap(1, 2); } }
        nodes.push((n.element.name.to_string(), if skin.is_some() { None } else { Some(0) }, if skin.is_some() { Transform::IDENTITY } else { parts(grow * m4(&n.node_to_world)) }, geo));
    }
    if nodes.len() == 1 && skeleton.is_none() { return err(format!("{id}: there is no mesh in this file")); }

    let mut clips = Vec::new();
    if let Some(sk) = &skeleton {
        for a in &scene.anim_stacks {
            let Ok(baked) = ufbx::bake_anim(&scene, &a.anim, BakeOpts { resample_rate: 30.0, ..default() }) else { continue };
            // Not every program writes down how long its clip is; then the keys tell.
            let (begin, end) = if a.time_end - a.time_begin > 0.02 { (a.time_begin, a.time_end) } else { (baked.key_time_min, baked.key_time_max) };
            let len = (end - begin) as f32;
            if !(0.02..3600.0).contains(&len) { continue; }
            let moved: HashMap<u32, &ufbx::BakedNode> = baked.nodes.iter().map(|n| (n.typed_id, n)).collect();
            let frames = (len * 30.0).ceil() as usize + 1;
            let local = |n: &ufbx::Node, t: f64| match moved.get(&n.element.typed_id) {
                Some(b) => Affine3A::from_scale_rotation_translation(v3(ufbx::evaluate_baked_vec3(&b.scale_keys, t)), q4(ufbx::evaluate_baked_quat(&b.rotation_keys, t)), v3(ufbx::evaluate_baked_vec3(&b.translation_keys, t))),
                None => t4(&n.local_transform),
            };
            let mut data: Vec<(usize, Option<Vec<Vec3>>, Option<Vec<Quat>>, Option<Vec<Vec3>>)> = Vec::new();
            for (j, n) in need.iter().enumerate() {
                let (mut p, mut r, mut s) = (vec![], vec![], vec![]);
                for f in 0..frames {
                    let t = begin + f as f64 / (frames - 1) as f64 * len as f64;
                    let mut m = local(n, t);
                    // Plain nodes between a bone and the next bone above it move it as well.
                    let mut up = n.parent.as_deref();
                    while let Some(k) = up.filter(|k| !joint_of.contains_key(&k.element.typed_id)) { m = local(k, t) * m; up = k.parent.as_deref(); }
                    if sk.parents[j].is_none() { m = grow * m; }
                    let x = parts(m);
                    // The short way round, or blends between frames would spin.
                    let q = match r.last() { Some(l) if x.rotation.dot(*l) < 0.0 => -x.rotation, _ => x.rotation };
                    p.push(x.translation); r.push(q); s.push(x.scale);
                }
                data.push((j, Some(p), Some(r), Some(s)));
            }
            // "Armature|mixamo.com" says nothing; the file's name does.
            let mut name = a.element.name.rsplit('|').next().unwrap_or_default().to_string();
            if name.is_empty() || name == "mixamo.com" || name.starts_with("Take ") { name = path.file_stem().map_or("clip".into(), |s| s.to_string_lossy().to_string()); }
            let c = Arc::new(Clip::from_samples(name.clone(), len, frames, data, sk.names.len()));
            world.resource_mut::<Clips>().by_skeleton.insert((Arc::as_ptr(sk) as usize, name.clone()), c);
            if !clips.contains(&name) { clips.push(name); }
        }
    }
    Ok(Imported { nodes, skeleton, clips })
}
