use glam::*; use ugeo::*; use std::time::Instant;
fn main() {
    let mut g = prims::cuboid(vec3(1.0, 1.0, 4.0), 0.02, 2, UVec3::ONE);
    let (mut t, mut worst) = (0.0f32, 0.0f32);
    for i in 0..60 {
        let mut s = prims::cylinder(0.05, 0.05, 2.0, 24, 1, 0.0);
        s.transform(Affine3A::from_translation(vec3((i % 5) as f32 * 0.17 - 0.34, 0.0, (i / 5) as f32 * 0.3 - 1.7)));
        let a = Instant::now(); g = csg::boolean(&g, &s, csg::Op::Subtract); let d = a.elapsed().as_secs_f32() * 1e3; t += d; worst = worst.max(d);
    }
    println!("60 cuts {t:.0} ms, worst {worst:.1} ms, {} tris, open {}", g.tri_count(), g.open_edges());
}
