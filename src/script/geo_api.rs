//! `geo`, `poly`, `sdf` and `noise` for scripts.
use super::opts::*;
use bevy::math::*;
use mlua::prelude::*;
use std::sync::Arc;
use ugeo::{Geo, Poly, Sdf, csg, fracture, noise, prims, sdf::NoiseKind, skin::BoneSeg, uv};

pub struct G(pub Geo);
pub struct P(pub Poly);
pub struct S(pub Sdf);

fn axis(s: &str) -> LuaResult<usize> {
    match s {
        "x" => Ok(0),
        "y" => Ok(1),
        "z" => Ok(2),
        _ => err(format!("axis must be \"x\", \"y\" or \"z\", got \"{s}\"")),
    }
}

pub fn list3(t: &LuaTable) -> LuaResult<Vec<Vec3>> {
    t.sequence_values::<V3>().map(|v| v.map(|v| v.0)).collect()
}
pub fn list2(t: &LuaTable) -> LuaResult<Vec<Vec2>> {
    t.sequence_values::<V2>().map(|v| v.map(|v| v.0)).collect()
}

/// A number or a function of 0..1 along a path, sampled to a smooth table.
fn curve(v: Option<LuaValue>, d: f32) -> LuaResult<Vec<f32>> {
    match v {
        None => Ok(vec![d]),
        Some(LuaValue::Function(f)) => (0..=64).map(|i| f.call::<f32>(i as f32 / 64.0)).collect(),
        Some(LuaValue::Table(t)) => t.sequence_values::<f32>().collect(),
        Some(LuaValue::Number(n)) => Ok(vec![n as f32]),
        Some(LuaValue::Integer(n)) => Ok(vec![n as f32]),
        Some(v) => err(format!("expected a number, a list of numbers or function(t), got {}", describe(&v))),
    }
}
fn sample(c: &[f32], t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0) * (c.len() - 1) as f32;
    let i = (x as usize).min(c.len().saturating_sub(2));
    if c.len() == 1 { c[0] } else { c[i] + (c[i + 1] - c[i]) * (x - i as f32) }
}

/// Size given either as `box(1, 2, 3, {...})` or `box(vec3(1, 2, 3), {...})`.
fn size_args(args: LuaMultiValue, lua: &Lua, what: &str) -> LuaResult<(Vec3, Opts)> {
    let v: Vec<LuaValue> = args.into_iter().collect();
    let num = |i: usize| v.get(i).and_then(|v| v.as_number().or(v.as_integer().map(|i| i as f64)));
    let (size, rest) = match (num(0), num(1), num(2)) {
        (Some(a), Some(b), Some(c)) => (vec3(a as f32, b as f32, c as f32), 3),
        (Some(a), None, _) => (Vec3::splat(a as f32), 1),
        _ => (V3::from_lua(v.first().cloned().unwrap_or(LuaNil), lua).map_err(|e| LuaError::runtime(format!("{what}: size: {}", plain(&e))))?.0, 1),
    };
    if size.min_element() <= 0.0 {
        return err(format!("{what}: every size must be greater than zero, got {size}"));
    }
    let t = match v.get(rest) {
        None | Some(LuaNil) => None,
        Some(LuaValue::Table(t)) => Some(t.clone()),
        Some(o) => return err(format!("{what}: expected an options table after the size, got {}", describe(o))),
    };
    Ok((size, Opts::new(t, what)))
}

type Chain = LuaAnyUserData;

pub fn register(lua: &Lua) -> LuaResult<()> {
    let g = lua.create_table()?;
    macro_rules! f { ($t:ident, $n:literal, $c:expr) => { $t.set($n, lua.create_function($c)?)?; }; }
    f!(g, "box", |lua, a: LuaMultiValue| {
        let (s, o) = size_args(a, lua, "geo.box")?;
        let r = prims::cuboid(s, o.f("bevel", 0.0)?, o.u("bevelSegs", 2)?, o.get::<V3>("segs")?.map_or(UVec3::ONE, |v| v.0.max(Vec3::ONE).as_uvec3()));
        o.finish()?;
        Ok(G(r))
    });
    f!(g, "sphere", |_, (r, o): (f32, Option<LuaTable>)| {
        let o = Opts::new(o, "geo.sphere");
        let s = o.u("segs", 32)?;
        let g = prims::sphere(r, s, o.u("rings", s / 2)?);
        o.finish()?;
        Ok(G(g))
    });
    f!(g, "ico", |_, (r, levels): (f32, Option<u32>)| Ok(G(prims::icosphere(r, levels.unwrap_or(3)))));
    f!(g, "cylinder", |_, (r, h, o): (f32, f32, Option<LuaTable>)| {
        let o = Opts::new(o, "geo.cylinder");
        let g = prims::cylinder(r, o.f("top", r)?, h, o.u("segs", 32)?, o.u("hsegs", 1)?, o.f("bevel", 0.0)?);
        o.finish()?;
        Ok(G(g))
    });
    f!(g, "cone", |_, (r, h, o): (f32, f32, Option<LuaTable>)| {
        let o = Opts::new(o, "geo.cone");
        let g = prims::cylinder(r, o.f("top", 0.0)?, h, o.u("segs", 32)?, o.u("hsegs", 1)?, o.f("bevel", 0.0)?);
        o.finish()?;
        Ok(G(g))
    });
    f!(g, "capsule", |_, (r, h, o): (f32, f32, Option<LuaTable>)| {
        let o = Opts::new(o, "geo.capsule");
        let g = prims::capsule(r, h, o.u("segs", 24)?, o.u("rings", 8)?);
        o.finish()?;
        Ok(G(g))
    });
    f!(g, "torus", |_, (r, tube, o): (f32, f32, Option<LuaTable>)| {
        let o = Opts::new(o, "geo.torus");
        let g = prims::torus(r, tube, o.u("segs", 48)?, o.u("sides", 16)?);
        o.finish()?;
        Ok(G(g))
    });
    f!(g, "plane", |_, (w, d, o): (f32, f32, Option<LuaTable>)| {
        let o = Opts::new(o, "geo.plane");
        let s = o.u("segs", 1)?;
        let g = prims::plane(w, d, o.u("segsX", s)?, o.u("segsZ", s)?);
        o.finish()?;
        Ok(G(g))
    });
    f!(g, "lathe", |_, (p, o): (LuaTable, Option<LuaTable>)| {
        let o = Opts::new(o, "geo.lathe");
        let g = prims::lathe(&list2(&p)?, o.u("segs", 48)?, o.f("arc", 360.0)?, o.f("smooth", 35.0)?);
        o.finish()?;
        Ok(G(g))
    });
    f!(g, "extrude", |_, (p, depth, o): (LuaTable, f32, Option<LuaTable>)| {
        let o = Opts::new(o, "geo.extrude");
        let holes: Vec<Vec<Vec2>> = match o.get::<LuaTable>("holes")? { Some(t) => t.sequence_values::<LuaTable>().map(|h| list2(&h?)).collect::<LuaResult<_>>()?, None => vec![] };
        let g = prims::extrude(&list2(&p)?, &holes, depth, o.f("bevel", 0.0)?, o.u("bevelSegs", 2)?, o.u("segs", 1)?);
        o.finish()?;
        Ok(G(g))
    });
    f!(g, "tube", |_, (p, r, o): (LuaTable, LuaValue, Option<LuaTable>)| {
        let o = Opts::new(o, "geo.tube");
        let r = curve(Some(r), 0.1)?;
        let g = prims::tube(&list3(&p)?, &|t| sample(&r, t), o.u("sides", 12)?, o.flag("closed", false)?, o.flag("caps", true)?);
        o.finish()?;
        Ok(G(g))
    });
    f!(g, "sweep", |_, (section, path, o): (LuaTable, LuaTable, Option<LuaTable>)| {
        let o = Opts::new(o, "geo.sweep");
        let (s, t) = (curve(o.get("scale")?, 1.0)?, curve(o.get("twist")?, 0.0)?);
        let g = prims::sweep(&list2(&section)?, &list3(&path)?, o.flag("closed", false)?, o.flag("caps", true)?, &|k| Vec2::splat(sample(&s, k)), &|k| sample(&t, k), o.f("smooth", 35.0)?);
        o.finish()?;
        Ok(G(g))
    });
    f!(g, "loft", |_, (rings, o): (LuaTable, Option<LuaTable>)| {
        let o = Opts::new(o, "geo.loft");
        let r: Vec<Vec<Vec3>> = rings.sequence_values::<LuaTable>().map(|h| list3(&h?)).collect::<LuaResult<_>>()?;
        let g = prims::loft(&r, o.flag("closed", true)?, o.flag("caps", true)?, o.f("smooth", 35.0)?).map_err(LuaError::runtime)?;
        o.finish()?;
        Ok(G(g))
    });
    f!(g, "hull", |_, p: LuaTable| Ok(G(prims::hull(&list3(&p)?).map_err(LuaError::runtime)?)));
    f!(g, "mesh", |_, t: LuaTable| {
        let o = Opts::new(Some(t), "geo.mesh");
        let pos = list3(&o.get::<LuaTable>("pos")?.ok_or(LuaError::runtime("geo.mesh needs `pos`, a list of vectors"))?)?;
        let idx: Vec<u32> = o.get::<LuaTable>("idx")?.ok_or(LuaError::runtime("geo.mesh needs `idx`, a flat list of vertex numbers starting at 1"))?.sequence_values::<u32>().collect::<LuaResult<_>>()?;
        if let Some(i) = idx.iter().find(|i| **i == 0 || **i as usize > pos.len()) {
            return err(format!("geo.mesh: index {i} is outside 1..{}", pos.len()));
        }
        if idx.len() % 3 != 0 {
            return err("geo.mesh: `idx` must hold three numbers per triangle");
        }
        let mut g = Geo::from_tris(pos, idx.iter().map(|i| i - 1).collect());
        if o.get::<LuaTable>("uv")?.is_none() {
            uv::box_project(&mut g, 1.0);
        }
        let _ = o.finish()?;
        Ok(G(g))
    });
    f!(g, "merge", |_, t: LuaTable| {
        let mut g = Geo::new();
        for x in t.sequence_values::<LuaUserDataRef<G>>() {
            g.merge(&x?.0);
        }
        Ok(G(g))
    });
    f!(g, "spline", |lua, (p, n, closed): (LuaTable, usize, Option<bool>)| lua.create_sequence_from(prims::spline(&list3(&p)?, n.clamp(2, 100_000), closed.unwrap_or(false)).into_iter().map(V3)));
    lua.globals().set("geo", g)?;

    let p = lua.create_table()?;
    f!(p, "box", |lua, a: LuaMultiValue| { let (s, o) = size_args(a, lua, "poly.box")?; let r = Poly::cuboid(s, o.get::<V3>("segs")?.map_or(UVec3::ONE, |v| v.0.as_uvec3())); o.finish()?; Ok(P(r)) });
    f!(p, "grid", |_, (w, d, sx, sz): (f32, f32, Option<u32>, Option<u32>)| Ok(P(Poly::grid(w, d, sx.unwrap_or(1), sz.unwrap_or(sx.unwrap_or(1))))));
    f!(p, "cylinder", |_, (r, h, o): (f32, f32, Option<LuaTable>)| { let o = Opts::new(o, "poly.cylinder"); let g = Poly::cylinder(r, o.f("top", r)?, h, o.u("sides", 16)?, o.u("hsegs", 1)?); o.finish()?; Ok(P(g)) });
    f!(p, "faces", |_, (v, f): (LuaTable, LuaTable)| {
        let faces: Vec<Vec<u32>> = f.sequence_values::<LuaTable>().map(|x| x?.sequence_values::<u32>().map(|i| i.and_then(|i| i.checked_sub(1).ok_or(LuaError::runtime("vertex numbers start at 1")))).collect()).collect::<LuaResult<_>>()?;
        Ok(P(Poly::from_faces(list3(&v)?, faces).map_err(LuaError::runtime)?))
    });
    lua.globals().set("poly", p)?;

    let s = lua.create_table()?;
    f!(s, "sphere", |_, r: f32| Ok(S(Sdf::sphere(r))));
    f!(s, "box", |lua, a: LuaMultiValue| { let (v, o) = size_args(a, lua, "sdf.box")?; let r = o.f("round", 0.0)?; o.finish()?; Ok(S(Sdf::cuboid(v, r))) });
    f!(s, "cylinder", |_, (r, h, round): (f32, f32, Option<f32>)| Ok(S(Sdf::cylinder(r, h, round.unwrap_or(0.0)))));
    f!(s, "capsule", |_, (a, b, ra, rb): (V3, V3, f32, Option<f32>)| Ok(S(Sdf::capsule(a.0, b.0, ra, rb.unwrap_or(ra)))));
    f!(s, "torus", |_, (r, t): (f32, f32)| Ok(S(Sdf::torus(r, t))));
    f!(s, "cone", |_, (a, h, b): (f32, f32, Option<f32>)| Ok(S(Sdf::cone(a, b.unwrap_or(0.0), h))));
    f!(s, "ellipsoid", |_, r: V3| Ok(S(Sdf::ellipsoid(r.0))));
    f!(s, "plane", |_, (n, d): (V3, Option<f32>)| Ok(S(Sdf::plane(n.0, d.unwrap_or(0.0)))));
    f!(s, "octahedron", |_, r: f32| Ok(S(Sdf::octahedron(r))));
    f!(s, "prism", |_, (n, r, h): (u32, f32, f32)| Ok(S(Sdf::prism(n, r, h))));
    f!(s, "gyroid", |_, (cell, t): (f32, f32)| Ok(S(Sdf::gyroid(cell, t))));
    f!(s, "extrude", |_, (p, d): (LuaTable, f32)| Ok(S(Sdf::extrude(list2(&p)?, d))));
    f!(s, "revolve", |_, p: LuaTable| Ok(S(Sdf::revolve(list2(&p)?))));
    f!(s, "tube", |_, (p, r): (LuaTable, LuaValue)| {
        let (p, r) = (list3(&p)?, curve(Some(r), 0.1)?);
        if p.len() < 2 { return err("sdf.tube needs at least two points"); }
        let n = (p.len() - 1) as f32;
        Ok(S(Sdf::tube(p.into_iter().enumerate().map(|(i, p)| (p, sample(&r, i as f32 / n))).collect())))
    });
    f!(s, "mesh", |_, g: LuaUserDataRef<G>| Ok(S(Sdf::mesh(&g.0))));
    f!(s, "union", |_, (t, k): (LuaTable, Option<f32>)| {
        let l: Vec<Sdf> = t.sequence_values::<LuaUserDataRef<S>>().map(|s| Ok(s?.0.clone())).collect::<LuaResult<_>>()?;
        if l.is_empty() { return err("sdf.union needs at least one shape"); }
        Ok(S(Sdf::union(l, k.unwrap_or(0.0))))
    });
    f!(s, "custom", |_, (fun, o): (LuaFunction, LuaTable)| {
        // Sampled once on the script thread, then read from worker threads.
        let o = Opts::new(Some(o), "sdf.custom");
        let (Some(V3(lo)), Some(V3(hi))) = (o.get("min")?, o.get("max")?) else { return err("sdf.custom needs `min` and `max` corners") };
        let cell = o.f("cell", (hi - lo).max_element() / 48.0)?;
        o.finish()?;
        let n = ((hi - lo) / cell).ceil().as_uvec3() + UVec3::splat(2);
        if n.x as u64 * n.y as u64 * n.z as u64 > 4_000_000 { return err(format!("sdf.custom: {n} samples is too many, raise `cell`")); }
        let mut d = Vec::with_capacity((n.x * n.y * n.z) as usize);
        for z in 0..n.z { for y in 0..n.y { for x in 0..n.x { d.push(fun.call::<f32>(V3(lo + uvec3(x, y, z).as_vec3() * cell))?); } } }
        let f = move |p: Vec3| {
            let q = ((p - lo) / cell).clamp(Vec3::ZERO, n.as_vec3() - 1.001);
            let (i, f) = (q.as_uvec3(), q.fract());
            let at = |a: u32, b: u32, c: u32| d[((i.x + a) + n.x * ((i.y + b) + n.y * (i.z + c))) as usize];
            let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
            let v = l(l(l(at(0, 0, 0), at(1, 0, 0), f.x), l(at(0, 1, 0), at(1, 1, 0), f.x), f.y), l(l(at(0, 0, 1), at(1, 0, 1), f.x), l(at(0, 1, 1), at(1, 1, 1), f.x), f.y), f.z);
            v + (p - p.clamp(lo, hi)).length()
        };
        Ok(S(Sdf::field(Arc::new(f), lo, hi, 2.0)))
    });
    lua.globals().set("sdf", s)?;

    let n = lua.create_table()?;
    f!(n, "perlin", |_, (p, seed): (V3, Option<u32>)| Ok(noise::perlin(p.0, seed.unwrap_or(0))));
    f!(n, "fbm", |_, (p, oct, seed): (V3, Option<u32>, Option<u32>)| Ok(noise::fbm(p.0, oct.unwrap_or(5), 0.5, 2.0, seed.unwrap_or(0))));
    f!(n, "ridged", |_, (p, oct, seed): (V3, Option<u32>, Option<u32>)| Ok(noise::ridged(p.0, oct.unwrap_or(5), 0.5, 2.0, seed.unwrap_or(0))));
    f!(n, "cells", |_, (p, seed): (V3, Option<u32>)| Ok(noise::worley(p.0, seed.unwrap_or(0))));
    f!(n, "curl", |_, (p, seed): (V3, Option<u32>)| Ok(V3(noise::curl(p.0, seed.unwrap_or(0)))));
    lua.globals().set("noise", n)?;
    Ok(())
}

impl LuaUserData for G {
    fn add_fields<F: LuaUserDataFields<Self>>(f: &mut F) {
        f.add_field_method_get("tris", |_, g| Ok(g.0.tri_count()));
        f.add_field_method_get("verts", |_, g| Ok(g.0.pos.len()));
        f.add_field_method_get("min", |_, g| Ok(V3(g.0.bounds().0)));
        f.add_field_method_get("max", |_, g| Ok(V3(g.0.bounds().1)));
        f.add_field_method_get("size", |_, g| { let (a, b) = g.0.bounds(); Ok(V3(b - a)) });
        f.add_field_method_get("center", |_, g| { let (a, b) = g.0.bounds(); Ok(V3((a + b) * 0.5)) });
        f.add_field_method_get("volume", |_, g| Ok(g.0.volume()));
        f.add_field_method_get("area", |_, g| Ok(g.0.area()));
        f.add_field_method_get("openEdges", |_, g| Ok(g.0.open_edges()));
    }
    fn add_methods<M: LuaUserDataMethods<Self>>(m: &mut M) {
        // Every modifier edits in place and returns the same object for chaining.
        macro_rules! ch {
            ($n:literal, |$g:ident, $a:pat_param => $t:ty| $b:expr) => {
                m.add_function($n, |_, (ud, $a): (Chain, $t)| {
                    {
                        let mut r = ud.borrow_mut::<G>()?;
                        let $g = &mut r.0;
                        $b;
                    }
                    Ok(ud)
                });
            };
        }
        m.add_method("clone", |_, g, ()| Ok(G(g.0.clone())));
        m.add_meta_method("__add", |_, a, b: LuaUserDataRef<G>| { let mut g = a.0.clone(); g.merge(&b.0); Ok(G(g)) });
        m.add_meta_method("__tostring", |_, g, ()| { let (a, b) = g.0.bounds(); Ok(format!("Geo({} tris, {:.2?} to {:.2?}, materials: {})", g.0.tri_count(), a.to_array(), b.to_array(), g.0.mats.join(", "))) });
        ch!("add", |g, o => LuaUserDataRef<G>| g.merge(&o.0));
        ch!("move", |g, V3(v) => V3| g.transform(Affine3A::from_translation(v)));
        ch!("rotate", |g, Rot(q) => Rot| g.transform(Affine3A::from_quat(q)));
        ch!("scale", |g, V3(v) => V3| g.transform(Affine3A::from_scale(v)));
        m.add_function("recenter", |_, (ud, how): (Chain, Option<String>)| {
            {
                let g = &mut ud.borrow_mut::<G>()?.0;
                let (a, b) = g.bounds();
                let mut c = -(a + b) * 0.5;
                match how.as_deref() { None => {} Some("bottom") => c.y = -a.y, Some("top") => c.y = -b.y, Some(o) => return err(format!("recenter: use nothing, \"bottom\" or \"top\", got \"{o}\"")) }
                g.transform(Affine3A::from_translation(c));
            }
            Ok(ud)
        });
        ch!("mat", |g, s => String| g.set_material(&s));
        m.add_function("color", |lua, (ud, c): (Chain, LuaValue)| {
            if let LuaValue::Function(f) = &c {
                let n = ud.borrow::<G>()?.0.pos.len();
                for i in 0..n {
                    let (p, nr) = { let g = ud.borrow::<G>()?; (g.0.pos[i], g.0.nrm[i]) };
                    let c = f.call::<Col>((V3(p), V3(nr)))?.0;
                    ud.borrow_mut::<G>()?.0.col[i] = c;
                }
            } else {
                let c = Col::from_lua(c, lua)?.0;
                ud.borrow_mut::<G>()?.0.set_color(c);
            }
            Ok(ud)
        });
        ch!("flat", |g, _x => ()| g.flat());
        ch!("smooth", |g, a => Option<f32>| g.compute_normals(a.unwrap_or(180.0)));
        ch!("flip", |g, _x => ()| g.flip());
        ch!("twist", |g, (ax, d) => (String, f32)| g.twist(axis(&ax)?, d));
        ch!("bend", |g, (ax, to, d) => (String, String, f32)| g.bend(axis(&ax)?, axis(&to)?, d));
        ch!("taper", |g, (ax, a, b) => (String, f32, f32)| g.taper(axis(&ax)?, a, b));
        ch!("warp", |g, f => LuaFunction| { for i in 0..g.pos.len() { g.pos[i] = f.call::<V3>(V3(g.pos[i]))?.0; } g.compute_normals(40.0); });
        ch!("displace", |g, f => LuaFunction| {
            let (weld, avg) = g.welded_normals();
            let mut amt = vec![0.0; g.pos.len()];
            for i in 0..g.pos.len() { if weld[i] as usize == i { amt[i] = f.call::<f32>((V3(g.pos[i]), V3(avg[i])))?; } }
            for i in 0..g.pos.len() { let w = weld[i] as usize; g.pos[i] += avg[w] * amt[w]; }
            g.compute_normals(50.0);
        });
        ch!("roughen", |g, t => LuaTable| {
            let o = Opts::new(Some(t), "roughen");
            let (a, s, oc, sd, r, sm) = (o.f("amp", 0.05)?, o.f("scale", 0.5)?, o.u("octaves", 4)?, o.u("seed", 0)?, o.flag("ridged", false)?, o.f("smooth", 50.0)?);
            o.finish()?;
            g.roughen(a, s, oc, sd, r, sm);
        });
        ch!("subdivide", |g, n => Option<u32>| g.subdivide(n.unwrap_or(1)));
        ch!("subdivideTo", |g, l => f32| g.subdivide_to(l.max(1e-3)));
        ch!("relax", |g, (n, k) => (Option<u32>, Option<f32>)| g.relax(n.unwrap_or(5), k.unwrap_or(0.6), 60.0));
        ch!("mirror", |g, a => String| g.mirror(axis(&a)?));
        ch!("array", |g, (n, V3(o)) => (u32, V3)| g.array(n, o));
        ch!("radial", |g, (n, a, d) => (u32, Option<String>, Option<f32>)| g.radial(n, axis(a.as_deref().unwrap_or("y"))?, d.unwrap_or(360.0)));
        ch!("solidify", |g, t => f32| g.solidify(t));
        ch!("simplify", |g, (r, e) => (f32, Option<f32>)| *g = g.simplify(r, e.unwrap_or(0.02), false));
        ch!("masks", |g, (rays, dist) => (Option<u32>, Option<f32>)| g.bake_masks(rays.unwrap_or(48), dist.unwrap_or(0.0)));
        ch!("bone", |g, b => String| g.bind_bone(&b));
        ch!("cut", |g, (V3(n), d, cap) => (V3, Option<f32>, Option<String>)| *g = fracture::clip(g, n, d.unwrap_or(0.0), cap.as_deref().unwrap_or("")));
        m.add_function("uv", |_, (ud, mode, o): (Chain, String, Option<LuaTable>)| {
            {
                let g = &mut ud.borrow_mut::<G>()?.0;
                let o = Opts::new(o, "uv");
                let size = o.f("size", 1.0)?;
                match mode.as_str() {
                    "box" => uv::box_project(g, size),
                    "planar" => uv::planar(g, o.v3("axis", Vec3::Y)?, size),
                    "cylinder" => uv::cylindrical(g, size),
                    "sphere" => uv::spherical(g),
                    "fit" => uv::fit(g),
                    "unwrap" => uv::unwrap(g, o.f("angle", 50.0)?, o.f("padding", 0.01)?),
                    "transform" => uv::transform(g, o.get::<V2>("scale")?.map_or(Vec2::ONE, |v| v.0), o.get::<V2>("offset")?.map_or(Vec2::ZERO, |v| v.0), o.f("rotate", 0.0)?),
                    x => return err(unknown("uv", x, ["box", "planar", "cylinder", "sphere", "fit", "unwrap", "transform"].into_iter())),
                }
                o.finish()?;
            }
            Ok(ud)
        });
        for (n, op) in [("union", csg::Op::Union), ("subtract", csg::Op::Subtract), ("intersect", csg::Op::Intersect)] {
            // One mesh, or a list solved together.
            m.add_function(n, move |lua, (ud, o): (Chain, LuaValue)| {
                let tools: Vec<LuaUserDataRef<G>> = match &o {
                    LuaValue::Table(t) => t.sequence_values().collect::<LuaResult<_>>()?,
                    LuaValue::UserData(_) => vec![lua.unpack(o.clone())?],
                    _ => return err(format!("{n} needs a mesh or a list of meshes")),
                };
                let r = {
                    let g = ud.borrow::<G>()?;
                    for (which, x) in std::iter::once(("the first".to_string(), &g.0)).chain(tools.iter().enumerate().map(|(i, t)| (if tools.len() == 1 { "the second".into() } else { format!("tool {}", i + 1) }, &t.0))) {
                        if x.open_edges() > 0 {
                            return err(format!("{n}: {which} mesh is not closed ({} open edges). Booleans need solid shapes; use solidify() on surfaces", x.open_edges()));
                        }
                    }
                    csg::boolean_many(&g.0, &tools.iter().map(|t| &t.0).collect::<Vec<_>>(), op)
                };
                ud.borrow_mut::<G>()?.0 = r;
                Ok(ud)
            });
        }
        m.add_function("skin", |_, (ud, bones, o): (Chain, LuaTable, Option<LuaTable>)| {
            let o = Opts::new(o, "skin");
            let (sharp, smooth) = (o.f("sharpness", 4.0)?, o.u("smoothing", 3)?);
            o.finish()?;
            let b: Vec<BoneSeg> = bones.sequence_values::<LuaTable>().map(|t| { let o = Opts::new(Some(t?), "skin bone"); Ok(BoneSeg { name: o.text("name")?, a: o.v3("from", Vec3::ZERO)?, b: o.v3("to", Vec3::ZERO)?, radius: o.f("radius", 0.1)? }) }).collect::<LuaResult<_>>()?;
            ud.borrow_mut::<G>()?.0.bind_auto(&b, sharp, smooth);
            Ok(ud)
        });
        m.add_method("parts", |lua, g, ()| lua.create_sequence_from(g.0.split_loose().into_iter().map(G)));
        m.add_method("fracture", |lua, g, o: Option<LuaTable>| {
            let o = Opts::new(o, "fracture");
            let (n, seed, inner, focus) = (o.u("pieces", 16)?, o.u("seed", 1)?, o.text("inner")?, o.get::<V3>("focus")?.map(|v| v.0));
            o.finish()?;
            lua.create_sequence_from(fracture::voronoi(&g.0, n as usize, seed as u64, &inner, focus).into_iter().map(G))
        });
        m.add_method("points", |lua, g, (n, seed): (usize, Option<u64>)| {
            let t = lua.create_table()?;
            for (p, nrm, _) in g.0.scatter_points(n, seed.unwrap_or(1)) {
                let r = lua.create_table()?;
                r.set("pos", V3(p))?;
                r.set("normal", V3(nrm))?;
                t.push(r)?;
            }
            Ok(t)
        });
        m.add_method("sdf", |_, g, ()| Ok(S(Sdf::mesh(&g.0))));
        m.add_method("poly", |_, g, ()| Ok(P(Poly::from_geo(&g.0))));
    }
}

impl LuaUserData for P {
    fn add_fields<F: LuaUserDataFields<Self>>(f: &mut F) {
        f.add_field_method_get("faces", |_, p| Ok(p.0.faces.len()));
        f.add_field_method_get("selected", |_, p| Ok(p.0.selected().len()));
    }
    fn add_methods<M: LuaUserDataMethods<Self>>(m: &mut M) {
        macro_rules! ch {
            ($n:literal, |$g:ident, $a:pat_param => $t:ty| $b:expr) => {
                m.add_function($n, |_, (ud, $a): (Chain, $t)| {
                    {
                        let mut r = ud.borrow_mut::<P>()?;
                        let $g = &mut r.0;
                        $b;
                    }
                    Ok(ud)
                });
            };
        }
        m.add_method("clone", |_, p, ()| Ok(P(p.0.clone())));
        m.add_meta_method("__tostring", |_, p, ()| Ok(format!("Poly({} faces, {} selected)", p.0.faces.len(), p.0.selected().len())));
        // "all", "none", "invert", "top", "bottom", "sides", a direction, a tag, or function(face).
        m.add_function("select", |lua, (ud, how, tol): (Chain, LuaValue, Option<f32>)| {
            let n = ud.borrow::<P>()?.0.faces.len();
            let lim = tol.unwrap_or(30.0).to_radians().cos();
            let toward = |d: Vec3| -> LuaResult<Vec<bool>> { let p = ud.borrow::<P>()?; Ok((0..n).map(|f| p.0.normal(f).dot(d.normalize_or(Vec3::Y)) > lim).collect()) };
            let sel: Vec<bool> = match &how {
                LuaValue::Function(f) => {
                    let mut v = Vec::with_capacity(n);
                    for i in 0..n {
                        let t = lua.create_table()?;
                        {
                            let p = ud.borrow::<P>()?;
                            t.set("index", i + 1)?;
                            t.set("normal", V3(p.0.normal(i)))?;
                            t.set("center", V3(p.0.center(i)))?;
                            t.set("area", p.0.area(i))?;
                            t.set("mat", p.0.mats[p.0.faces[i].mat as usize].as_str())?;
                            t.set("tag", p.0.tags[p.0.faces[i].tag as usize].as_str())?;
                            t.set("selected", p.0.sel[i])?;
                        }
                        v.push(f.call::<bool>(t)?);
                    }
                    v
                }
                LuaValue::String(s) => match s.to_string_lossy().as_str() {
                    "all" => vec![true; n],
                    "none" => vec![false; n],
                    "invert" => ud.borrow::<P>()?.0.sel.iter().map(|s| !s).collect(),
                    "top" => toward(Vec3::Y)?,
                    "bottom" => toward(Vec3::NEG_Y)?,
                    "sides" => { let p = ud.borrow::<P>()?; (0..n).map(|f| p.0.normal(f).y.abs() < 0.5).collect() }
                    tag => {
                        let p = ud.borrow::<P>()?;
                        let Some(t) = p.0.tags.iter().position(|t| t == tag) else { return err(format!("select: no faces are tagged \"{tag}\". Use all, none, invert, top, bottom, sides, a direction, function(face), or a name set with tag()")) };
                        p.0.faces.iter().map(|f| f.tag as usize == t).collect()
                    }
                },
                v => toward(V3::from_lua(v.clone(), lua)?.0)?,
            };
            ud.borrow_mut::<P>()?.0.sel = sel;
            Ok(ud)
        });
        // Faces by number, as the modelling view writes them.
        ch!("pick", |p, l => Vec<usize>| { let n = p.faces.len(); if let Some(b) = l.iter().find(|i| **i == 0 || **i > n) { return err(format!("pick: there is no face {b}; this shape has {n} faces")); } p.sel = vec![false; n]; for i in l { p.sel[i - 1] = true; } });
        ch!("grow", |p, n => Option<u32>| p.grow(n.unwrap_or(1)));
        ch!("extrude", |p, (d, o) => (f32, Option<LuaTable>)| {
            let o = Opts::new(o, "extrude");
            let (ind, dir, sc, st) = (o.flag("individual", false)?, o.get::<V3>("dir")?.map(|v| v.0), o.f("scale", 1.0)?, o.u("steps", 1)?);
            o.finish()?;
            p.extrude(d, ind, dir, sc, st);
        });
        ch!("inset", |p, (a, o) => (f32, Option<LuaTable>)| {
            let o = Opts::new(o, "inset");
            let (d, i) = (o.f("depth", 0.0)?, o.flag("individual", false)?);
            o.finish()?;
            p.inset(a, d, i);
        });
        ch!("move", |p, V3(v) => V3| p.transform_sel(Affine3A::from_translation(v), None));
        ch!("rotate", |p, (Rot(q), c) => (Rot, Option<V3>)| p.transform_sel(Affine3A::from_quat(q), c.map(|c| c.0)));
        ch!("scale", |p, (V3(v), c) => (V3, Option<V3>)| p.transform_sel(Affine3A::from_scale(v), c.map(|c| c.0)));
        ch!("delete", |p, _x => ()| p.delete_sel());
        ch!("bridge", |p, _x => ()| p.bridge().map_err(LuaError::runtime)?);
        ch!("cut", |p, (V3(n), d) => (V3, Option<f32>)| p.cut(n, d.unwrap_or(0.0)));
        ch!("bevel", |p, (w, o) => (f32, Option<LuaTable>)| {
            let o = Opts::new(o, "bevel");
            let (segs, ang, border) = (o.u("segs", 2)?, o.f("angle", 30.0)?, o.flag("border", false)?);
            o.finish()?;
            let e = if border { p.sel_border() } else { p.sharp_edges(ang) };
            p.bevel(&e, w, segs);
        });
        ch!("crease", |p, (w, o) => (Option<f32>, Option<LuaTable>)| {
            let o = Opts::new(o, "crease");
            let (ang, border) = (o.f("angle", 30.0)?, o.flag("border", false)?);
            o.finish()?;
            let e = if border { p.sel_border() } else { p.sharp_edges(ang) };
            p.set_crease(&e, w.unwrap_or(10.0));
        });
        ch!("subdivide", |p, n => Option<u32>| p.subdivide(n.unwrap_or(1)));
        ch!("mat", |p, s => String| p.paint_sel(&s));
        ch!("tag", |p, s => String| p.tag_sel(&s));
        m.add_method("geo", |_, p, a: Option<f32>| Ok(G(p.0.to_geo(a.unwrap_or(35.0)))));
        m.add_method("lattice", |_, p, (r, s): (f32, Option<u32>)| Ok(G(p.0.lattice(r, s.unwrap_or(8)))));
    }
}

impl LuaUserData for S {
    fn add_methods<M: LuaUserDataMethods<Self>>(m: &mut M) {
        // Shapes are immutable: each call returns a new one.
        macro_rules! op { ($n:literal, |$s:ident, $a:pat_param => $t:ty| $b:expr) => { m.add_method($n, |_, s, $a: $t| { let $s = s.0.clone(); Ok(S($b)) }); }; }
        op!("move", |s, V3(v) => V3| s.transform(Affine3A::from_translation(v)));
        op!("rotate", |s, Rot(q) => Rot| s.transform(Affine3A::from_quat(q)));
        op!("scale", |s, V3(v) => V3| s.transform(Affine3A::from_scale(v)));
        op!("union", |s, (o, k) => (LuaUserDataRef<S>, Option<f32>)| Sdf::union(vec![s, o.0.clone()], k.unwrap_or(0.0)));
        op!("subtract", |s, (o, k) => (LuaUserDataRef<S>, Option<f32>)| s.subtract(o.0.clone(), k.unwrap_or(0.0)));
        op!("intersect", |s, (o, k) => (LuaUserDataRef<S>, Option<f32>)| s.intersect(o.0.clone(), k.unwrap_or(0.0)));
        op!("morph", |s, (o, t) => (LuaUserDataRef<S>, f32)| s.morph(o.0.clone(), t));
        op!("round", |s, r => f32| s.round(r));
        op!("shell", |s, t => f32| s.shell(t));
        op!("elongate", |s, V3(v) => V3| s.elongate(v));
        op!("twist", |s, d => f32| s.twist(d));
        op!("bend", |s, d => f32| s.bend(d));
        op!("mirror", |s, a => String| s.mirror(a.contains('x'), a.contains('y'), a.contains('z')));
        op!("array", |s, (n, V3(d)) => (V3, V3)| s.repeat(d, n.0.max(Vec3::ONE).as_uvec3()));
        op!("radial", |s, n => u32| s.radial(n));
        op!("warp", |s, (a, sc, seed) => (f32, f32, Option<u32>)| s.warp(a, sc, seed.unwrap_or(0)));
        op!("color", |s, c => Col| s.paint(c.0));
        op!("mat", |s, n => String| s.material(&n));
        m.add_method("roughen", |_, s, t: LuaTable| {
            let o = Opts::new(Some(t), "sdf roughen");
            let kind = match o.s("kind")?.as_deref() { None | Some("fbm") => NoiseKind::Fbm, Some("ridged") => NoiseKind::Ridged, Some("cells") => NoiseKind::Cells, Some(k) => return err(unknown("roughen kind", k, ["fbm", "ridged", "cells"].into_iter())) };
            let r = s.0.clone().roughen(o.f("amp", 0.05)?, o.f("scale", 0.5)?, o.u("octaves", 4)?, o.u("seed", 0)?, kind);
            o.finish()?;
            Ok(S(r))
        });
        m.add_method("dist", |_, s, V3(p): V3| Ok(s.0.eval(p)));
        m.add_method("geo", |_, s, o: Option<LuaTable>| {
            let o = Opts::new(o, "sdf geo");
            let (a, b) = s.0.bounds();
            let voxel = match o.get::<f32>("voxel")? { Some(v) => v, None => (b - a).max_element() / o.f("res", 64.0)?.max(4.0) };
            let (sharp, smooth, simp) = (o.f("sharp", 0.9)?, o.f("smooth", 40.0)?, o.flag("simplify", true)?);
            o.allow(&["res"]);
            o.finish()?;
            Ok(G(s.0.mesh_surface(voxel, sharp, smooth, simp).map_err(LuaError::runtime)?))
        });
        m.add_meta_method("__tostring", |_, s, ()| { let (a, b) = s.0.bounds(); Ok(format!("Sdf({:.2?} to {:.2?})", a.to_array(), b.to_array())) });
    }
}
