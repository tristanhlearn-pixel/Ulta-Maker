use std::f32::consts::PI;
use ugeo::{csg::*, glam::*, prims::*, sdf::NoiseKind, skin::BoneSeg, *};

fn solid(name: &str, g: &Geo, volume: f32, tol: f32) {
    g.validate().unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(g.open_edges(), 0, "{name} is not watertight");
    let v = g.volume();
    assert!(tol.is_infinite() || (v - volume).abs() <= volume.abs() * tol, "{name}: volume {v}, expected {volume}");
    // Shading normals must agree with the winding.
    let bad = (0..g.tri_count()).filter(|t| { let [a, b, c] = g.tri(*t); let n = (b - a).cross(c - a); let m = g.nrm[g.idx[t * 3] as usize]; n.length() > 1e-6 && n.normalize().dot(m) < -0.05 }).count();
    assert!(bad * 100 <= g.tri_count(), "{name}: {bad} of {} normals face inward", g.tri_count());
}

#[test]
fn primitives_are_closed_with_the_right_volume() {
    solid("box", &cuboid(vec3(1., 2., 3.), 0.0, 1, UVec3::ONE), 6.0, 1e-4);
    solid("segmented box", &cuboid(vec3(1., 2., 3.), 0.0, 1, uvec3(2, 3, 4)), 6.0, 1e-4);
    solid("bevelled box", &cuboid(vec3(1., 2., 3.), 0.1, 4, UVec3::ONE), 5.948, 5e-3);
    solid("sphere", &sphere(1.0, 64, 32), 4.0 / 3.0 * PI, 1e-2);
    solid("ico", &icosphere(1.0, 4), 4.0 / 3.0 * PI, 1e-2);
    solid("cylinder", &cylinder(0.5, 0.5, 2.0, 64, 1, 0.0), PI * 0.5, 1e-2);
    solid("bevelled cylinder", &cylinder(0.5, 0.5, 2.0, 64, 3, 0.05), PI * 0.5, 2e-2);
    solid("cone", &cylinder(0.5, 0.0, 2.0, 64, 1, 0.0), PI * 0.25 * 2.0 / 3.0, 1e-2);
    solid("capsule", &capsule(0.5, 1.0, 48, 12), PI * 0.25 + 4.0 / 3.0 * PI * 0.125, 1e-2);
    solid("torus", &torus(1.0, 0.25, 96, 32), 2.0 * PI * PI * 0.0625, 1e-2);
    solid("tube", &tube(&spline(&[Vec3::ZERO, vec3(0., 1., 0.), vec3(1., 2., 0.)], 32, false), &|_| 0.1, 24, false, true), 0.0, f32::INFINITY);
    solid("ring sweep", &tube(&(0..64).map(|i| { let a = i as f32 / 64.0 * 2.0 * PI; vec3(a.sin(), 0.1 * (3.0 * a).sin(), a.cos()) }).collect::<Vec<_>>(), &|_| 0.1, 16, true, false), PI * 0.01 * 2.0 * PI, 0.1);
    let sq = |s: f32| vec![vec2(-s, -s), vec2(s, -s), vec2(s, s), vec2(-s, s)];
    solid("extrude", &extrude(&sq(1.0), &[sq(0.5)], 1.0, 0.0, 1, 1), 3.0, 1e-3);
    solid("bevelled extrude", &extrude(&sq(1.0), &[sq(0.5)], 1.0, 0.05, 3, 2), 3.0, 2e-2);
    solid("hull", &hull(&(0..8).map(|i| vec3((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2) as f32)).collect::<Vec<_>>()).unwrap(), 1.0, 1e-4);
    assert!(hull(&[Vec3::ZERO, Vec3::X, Vec3::Y, vec3(1., 1., 0.)]).is_err());
}

#[test]
fn modifiers_keep_meshes_sound() {
    let base = || cuboid(vec3(0.5, 2.0, 0.5), 0.05, 2, uvec3(2, 12, 2));
    let mut g = base();
    g.twist(1, 90.0);
    solid("twist", &g, 0.5, 0.05);
    let mut g = base();
    g.bend(1, 0, 90.0);
    solid("bend", &g, 0.5, 0.05);
    let mut g = base();
    g.taper(1, 1.0, 0.5);
    solid("taper", &g, 0.5 * 0.5833, 0.05);
    let mut g = icosphere(1.0, 4);
    g.roughen(0.1, 0.5, 5, 3, true, 60.0);
    solid("rock", &g, 4.0, 0.25);
    let mut g = base();
    g.transform(Affine3A::from_translation(vec3(1.0, 0.0, 0.0)));
    g.mirror(0);
    solid("mirror", &g, 1.0, 0.02);
    let mut g = base();
    g.subdivide_to(0.1);
    solid("subdivide_to", &g, 0.5, 0.02);
    let mut g = plane(1.0, 1.0, 4, 4);
    g.solidify(0.1);
    solid("solidify", &g, 0.1, 0.01);
    let mut g = base();
    g.bake_masks(64, 0.0);
    assert!(g.mask.iter().all(|m| m.is_finite()));
}

#[test]
fn polygon_modelling() {
    let mut p = Poly::cuboid(Vec3::ONE, UVec3::ONE);
    solid("poly box", &p.to_geo(30.0), 1.0, 1e-4);
    let e = p.sharp_edges(30.0);
    assert_eq!(e.len(), 12);
    p.bevel(&e, 0.1, 1);
    solid("chamfer", &p.to_geo(30.0), 0.95, 0.03);
    for s in [2, 3, 6] {
        let mut p = Poly::cuboid(Vec3::ONE, UVec3::ONE);
        p.bevel(&e, 0.1, s);
        let g = p.to_geo(30.0);
        let want = cuboid(Vec3::ONE, 0.1, s, UVec3::ONE).volume();
        solid("round bevel", &g, want, 0.02);
    }
    // One edge only: the two end faces gain a corner.
    let mut p = Poly::cuboid(Vec3::ONE, UVec3::ONE);
    let one = [*e.iter().min().unwrap()].into_iter().collect();
    p.bevel(&one, 0.2, 4);
    solid("single edge bevel", &p.to_geo(30.0), 1.0 - 0.04 * (1.0 - PI / 4.0), 0.01);

    let mut p = Poly::cuboid(Vec3::ONE, UVec3::ONE);
    p.sel = (0..6).map(|f| p.normal(f).y > 0.9).collect();
    p.inset(0.2, 0.0, false);
    p.extrude(-0.5, false, None, 1.0, 1);
    solid("inset + pocket", &p.to_geo(30.0), 1.0 - 0.36 * 0.5, 1e-3);
    let mut q = p.clone();
    let e = q.sharp_edges(30.0);
    q.bevel(&e, 0.03, 2);
    solid("bevelled pocket", &q.to_geo(30.0), 0.82, 0.03);
    p.sel = vec![true; p.faces.len()];
    p.subdivide(3);
    solid("subdivided pocket", &p.to_geo(60.0), 0.5, 0.5);

    let mut p = Poly::cuboid(Vec3::ONE, UVec3::ONE);
    let e = p.sharp_edges(30.0);
    p.set_crease(&e, 10.0);
    p.subdivide(3);
    solid("fully creased box stays a box", &p.to_geo(30.0), 1.0, 1e-3);

    let mut p = Poly::cuboid(Vec3::ONE, UVec3::ONE);
    p.cut(vec3(1.0, 1.0, 0.0), 0.1);
    solid("cut", &p.to_geo(30.0), 1.0, 1e-3);
    let mut p = Poly::cuboid(vec3(1., 1., 1.), UVec3::splat(3));
    p.sel = (0..p.faces.len()).map(|f| { let c = p.center(f); c.x.abs() < 0.1 && c.z.abs() < 0.1 }).collect();
    p.bridge().unwrap();
    solid("bridge makes a tunnel", &p.to_geo(30.0), 1.0 - 1.0 / 9.0, 1e-3);
    solid("lattice", &Poly::cuboid(Vec3::ONE, UVec3::ONE).lattice(0.05, 8), 0.0, f32::INFINITY);
    solid("round trip", &Poly::from_geo(&cuboid(Vec3::ONE, 0.0, 1, UVec3::splat(2))).to_geo(30.0), 1.0, 1e-4);
}

#[test]
fn booleans_are_watertight() {
    let a = cuboid(Vec3::ONE, 0.0, 1, UVec3::ONE);
    let mut b = a.clone();
    b.transform(Affine3A::from_translation(Vec3::splat(0.5)));
    solid("union", &boolean(&a, &b, Op::Union), 1.875, 1e-3);
    solid("subtract", &boolean(&a, &b, Op::Subtract), 0.875, 1e-3);
    solid("intersect", &boolean(&a, &b, Op::Intersect), 0.125, 1e-3);
    // Flush faces, the classic failure.
    let c = cuboid(vec3(0.5, 1.0, 0.5), 0.0, 1, UVec3::ONE);
    solid("flush subtract", &boolean(&a, &c, Op::Subtract), 0.75, 1e-3);
    let cyl = cylinder(0.3, 0.3, 2.0, 32, 1, 0.0);
    let drilled = boolean(&a, &cyl, Op::Subtract);
    solid("drill", &drilled, 1.0 - cyl.volume() / 2.0, 1e-2);
    let mut s = icosphere(0.65, 3);
    s.set_material("inner");
    let g = boolean(&drilled, &s, Op::Subtract);
    solid("sphere cut", &g, g.volume(), 1e-3);
    assert!(g.mats.iter().any(|m| m == "inner"));
}

#[test]
fn sdf_meshing() {
    solid("sphere", &Sdf::sphere(1.0).mesh_surface(0.05, 1.0, 40.0, true).unwrap(), 4.0 / 3.0 * PI, 0.01);
    let b = Sdf::cuboid(vec3(1., 2., 1.), 0.0).mesh_surface(0.07, 1.0, 30.0, true).unwrap();
    solid("sharp box", &b, 2.0, 0.01);
    assert!(b.tri_count() < 2000, "flat faces should simplify: {}", b.tri_count());
    solid("prism", &Sdf::prism(6, 0.5, 1.0).mesh_surface(0.04, 1.0, 30.0, true).unwrap(), 6.0 * 0.25 * (PI / 6.0).tan(), 0.02);
    solid("cone", &Sdf::cone(0.5, 0.2, 1.0).mesh_surface(0.03, 1.0, 30.0, true).unwrap(), PI / 3.0 * (0.25 + 0.1 + 0.04), 0.02);
    let blob = Sdf::union(vec![Sdf::sphere(0.5).paint(Vec4::new(1., 0., 0., 1.)), Sdf::sphere(0.5).transform(Affine3A::from_translation(vec3(0.6, 0., 0.))).paint(Vec4::new(0., 0., 1., 1.)).material("skin")], 0.3).subtract(Sdf::cuboid(Vec3::splat(0.4), 0.05), 0.05).roughen(0.02, 0.2, 3, 1, NoiseKind::Fbm);
    let g = blob.mesh_surface(0.03, 0.5, 60.0, true).unwrap();
    solid("blob", &g, g.volume(), 0.001);
    assert_eq!(g.mats.len(), 2);
    let m = Sdf::mesh(&icosphere(1.0, 3)).shell(0.1).intersect(Sdf::plane(Vec3::Y, 0.0), 0.0).mesh_surface(0.05, 1.0, 40.0, true).unwrap();
    solid("half shell from mesh", &m, 2.0 * PI * 0.1, 0.06);
    assert!(Sdf::plane(Vec3::Y, 0.0).mesh_surface(0.1, 1.0, 40.0, true).is_err());
    let grid = Sdf::sphere(0.2).repeat(vec3(1., 1., 1.), uvec3(3, 1, 2)).mesh_surface(0.03, 1.0, 40.0, true).unwrap();
    assert_eq!(grid.split_loose().len(), 6);
}

#[test]
fn lod_fracture_skin_uv() {
    let mut g = icosphere(1.0, 5);
    g.roughen(0.1, 0.4, 4, 1, false, 60.0);
    let l = g.simplify(0.1, 0.1, false);
    assert!(l.tri_count() < g.tri_count() / 5, "{} of {}", l.tri_count(), g.tri_count());
    solid("lod", &l, g.volume(), 0.05);
    // Foliage keeps its silhouette when thinned.
    let mut leaves = Geo::new();
    let mut rng = noise::Rng::new(3);
    for _ in 0..200 {
        let mut c = plane(0.3, 0.3, 1, 1);
        c.transform(Affine3A::from_translation(rng.dir() * rng.f32().cbrt()));
        leaves.merge(&c);
    }
    assert!(leaves.is_foliage() && !g.is_foliage());
    let t = leaves.thin(0.2);
    assert_eq!(t.tri_count(), 80);
    assert!(t.area() > leaves.area() * 0.6, "coverage {} of {}", t.area(), leaves.area());

    let mut o = g.clone();
    o.optimize();
    solid("optimize", &o, g.volume(), 1e-3);

    let b = cuboid(vec3(2., 2., 0.3), 0.0, 1, UVec3::ONE);
    let half = fracture::clip(&b, Vec3::X, 0.0, "cap");
    solid("clip", &half, 0.6, 1e-3);
    let parts = fracture::voronoi(&b, 20, 5, "inner", None);
    assert!(parts.len() >= 18);
    for p in &parts {
        solid("piece", p, p.volume(), 1e-3);
    }
    let sum: f32 = parts.iter().map(|p| p.volume()).sum();
    assert!((sum - 1.2).abs() < 0.01, "pieces should fill the original: {sum}");

    let mut arm = capsule(0.1, 1.0, 16, 6);
    arm.subdivide_to(0.08);
    arm.bind_auto(&[BoneSeg { name: "upperL".into(), a: vec3(0., -0.5, 0.), b: Vec3::ZERO, radius: 0.1 }, BoneSeg { name: "lowerL".into(), a: Vec3::ZERO, b: vec3(0., 0.5, 0.), radius: 0.1 }], 4.0, 2);
    assert!(arm.weights.iter().all(|w| (w.element_sum() - 1.0).abs() < 1e-3));
    arm.mirror(0);
    assert_eq!(arm.bones, ["upperL", "lowerL", "upperR", "lowerR"]);

    let mut c = cuboid(vec3(1., 2., 3.), 0.1, 2, UVec3::ONE);
    uv::unwrap(&mut c, 50.0, 0.01);
    c.validate().unwrap();
    assert!(c.uv.iter().all(|u| u.min_element() >= 0.0 && u.max_element() <= 1.0));
    for f in [uv::spherical as fn(&mut Geo), |g| uv::cylindrical(g, 1.0), |g| uv::box_project(g, 1.0), uv::fit] {
        let mut s = sphere(1.0, 16, 8);
        f(&mut s);
        solid("projected", &s, s.volume(), 1e-3);
    }
}

#[test]
fn repeated_cuts_never_leak() {
    let b = cuboid(vec3(2., 2., 0.3), 0.0, 1, UVec3::ONE);
    let mut rng = noise::Rng::new(1);
    for run in 0..150 {
        let mut c = b.clone();
        for step in 0..12 {
            c = fracture::clip(&c, rng.dir(), 0.05 + rng.f32() * 0.4, "in");
            if c.is_empty() {
                break;
            }
            assert_eq!(c.open_edges(), 0, "run {run}, cut {step}");
        }
    }
}

/// Slots, holes and engraving at millimetre scale, the way a detailed prop is made.
#[test]
fn many_small_booleans_stay_watertight() {
    for run in 0..2 {
        let mut rng = noise::Rng::new(run);
        let ring: Vec<Vec2> = (0..8).map(|i| { let a = (22.5 + i as f32 * 45.0f32).to_radians(); vec2(a.cos(), a.sin()) * 0.0238 }).collect();
        let mut g = extrude(&ring, &[], 0.3, 0.0012, 1, 1);
        let mut bore = cylinder(0.019, 0.019, 0.32, 32, 1, 0.0);
        bore.transform(Affine3A::from_rotation_x(std::f32::consts::FRAC_PI_2));
        g = csg::boolean(&g, &bore, csg::Op::Subtract);
        let start = g.volume();
        let mut slots = Vec::new();
        for i in 0..49 {
            let mut slot = cuboid(vec3(0.012, 0.0072, 0.031), 0.003, 2, UVec3::ONE);
            let a = (i % 7) as f32 * 0.7853982 + if run > 0 { rng.f32() } else { 0.0 };
            slot.transform(Affine3A::from_rotation_z(a) * Affine3A::from_translation(vec3(0.023, 0.0, -0.124 + (i / 7) as f32 * 0.041)));
            slots.push(slot);
        }
        let all = csg::boolean_many(&g, &slots.iter().collect::<Vec<_>>(), csg::Op::Subtract);
        assert_eq!(all.open_edges(), 0);
        for (i, s) in slots.iter().enumerate().take(if run == 0 { 49 } else { 14 }) {
            g = csg::boolean(&g, s, csg::Op::Subtract);
            assert_eq!(g.open_edges(), 0, "run {run}, slot {i}");
        }
        if run == 0 { assert!((all.volume() / g.volume() - 1.0).abs() < 1e-3, "both ways must agree"); }
        assert!(g.volume() < start * 0.95 && g.volume() > start * 0.3, "{} of {start}", g.volume());
    }
}

#[test]
fn stored_meshes_come_back_exactly_or_not_at_all() {
    let mut g = cuboid(vec3(1., 2., 3.), 0.1, 2, UVec3::ONE);
    g.bake_masks(16, 0.0);
    g.merge(&sphere(0.5, 16, 8));
    let mut w = store::Writer::default();
    w.geo(&g);
    let back = store::Reader(&w.0).geo().unwrap();
    assert!(back.pos == g.pos && back.nrm == g.nrm && back.idx == g.idx && back.mask == g.mask && back.mats == g.mats);
    // Cut short or scribbled on, it must be refused without panicking or allocating wildly.
    for n in (0..w.0.len()).step_by(w.0.len() / 97 + 1) {
        assert!(store::Reader(&w.0[..n]).geo().is_none());
        let mut b = w.0.clone();
        b[n] ^= 0xff;
        let _ = store::Reader(&b).geo();
    }
}

#[test]
fn wear_stays_on_the_bevels_of_a_plain_box() {
    let mut g = cuboid(vec3(1.0, 4.0, 1.0), 0.03, 2, UVec3::ONE);
    let before = g.tri_count();
    g.bake_masks(32, 0.0);
    assert_eq!(g.tri_count(), before);
    // Corners of the large faces are nearly flat; those of the bevels are worn.
    let (mut flat, mut worn) = (0, 0);
    for t in g.idx.chunks_exact(3) {
        let p = [t[0], t[1], t[2]].map(|i| g.pos[i as usize]);
        let big = (p[1] - p[0]).cross(p[2] - p[0]).length() > 0.5;
        for i in t { let e = g.mask[*i as usize].y; if big { assert!(e < 0.58, "{e}"); flat += 1; } else if e > 0.65 { worn += 1; } }
    }
    assert!(flat > 0 && worn > 0, "{flat} {worn}");
}
