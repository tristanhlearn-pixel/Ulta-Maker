mod app;
mod env;
mod gpu;
mod logs;
mod mat;
mod tex;

fn main() {
    use bevy::prelude::*;
    let t = std::time::Instant::now();
    let mut e = app::Engine::new(std::path::Path::new("."));
    eprintln!("boot {:?}", t.elapsed());
    let w = e.world();
    let set = tex::bake(w, &tex::TexSpec { size: uvec2(1024, 1024), code: "let b = bricks(uv, 6.0, 12.0, 0.08); let n = tfbm(uv, 16.0, 5); let m = smoothstep(0.0, 0.06, b.z + n * 0.03); s.height = m * (0.75 + 0.25 * b.w) + n * 0.12; s.albedo = mix(vec3<f32>(0.42,0.40,0.36), mix(srgb(0.55,0.25,0.18), srgb(0.7,0.38,0.27), b.w) * (0.85 + n * 0.5), m); s.rough = mix(0.95, 0.75 + n * 0.2, m); s.ao = mix(0.5, 1.0, m);".into(), functions: String::new(), uniforms: vec![], relief: 0.02, clamp: false, inputs: vec![] }).unwrap();
    let brick = mat::create(w, "brick", &mat::MatSpec { maps: set, size: 1.5, rough: 1.0, parallax: 0.03, ..Default::default() });
    let gold = mat::create(w, "gold", &mat::MatSpec { color: vec4(1.0, 0.76, 0.33, 1.0), metal: 1.0, rough: 0.2, surface: "s.rough = mix(0.12, 0.5, smoothstep(0.0, 0.3, noise3(c.wpos * 6.0)));".into(), ..Default::default() });
    let mk = |g: &ugeo::Geo| {
        let mut m = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::RENDER_WORLD);
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, g.pos.iter().map(|p| p.to_array()).collect::<Vec<_>>());
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, g.nrm.iter().map(|p| p.to_array()).collect::<Vec<_>>());
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, g.uv.iter().map(|p| p.to_array()).collect::<Vec<_>>());
        m.insert_indices(bevy::mesh::Indices::U32(g.idx.clone()));
        m
    };
    let mut wall = ugeo::prims::cuboid(vec3(4., 3., 0.4), 0.03, 2, UVec3::ONE);
    let hole = ugeo::prims::cylinder(0.8, 0.8, 1.0, 48, 1, 0.0);
    let mut h = hole; h.transform(bevy::math::Affine3A::from_rotation_x(1.5708));
    wall = ugeo::csg::boolean(&wall, &h, ugeo::csg::Op::Subtract);
    let blob = ugeo::Sdf::union(vec![ugeo::Sdf::sphere(0.45), ugeo::Sdf::torus(0.6, 0.12)], 0.2).mesh_surface(0.02, 0.8, 50.0, true).unwrap();
    for (g, m, p) in [(ugeo::prims::plane(30., 30., 1, 1), &brick, vec3(0., -1.5, 0.)), (wall, &brick, Vec3::ZERO), (blob, &gold, vec3(0., 0., 1.0))] {
        let mesh = w.resource_mut::<Assets<Mesh>>().add(mk(&g));
        let mut en = w.spawn((Mesh3d(mesh), Transform::from_translation(p)));
        m.insert(&mut en);
    }
    let cam = w.query_filtered::<Entity, With<env::MainCamera>>().single(w).unwrap();
    w.entity_mut(cam).insert(Transform::from_xyz(2.5, 1.2, 5.0).looking_at(Vec3::ZERO, Vec3::Y));
    let mut s = w.resource_mut::<env::EnvState>();
    s.env.cloud_cover = 0.5; s.env.fog_density = 0.01; s.env.aa = env::Aa::Smaa; s.fast = true; s.dirty = true;
    let t = std::time::Instant::now();
    let im = e.capture(uvec2(960, 540), 3).unwrap();
    eprintln!("capture {:?}", t.elapsed());
    let t = std::time::Instant::now();
    e.capture(uvec2(960, 540), 1).unwrap();
    eprintln!("second capture {:?}", t.elapsed());
    im.save(std::env::args().nth(1).unwrap()).unwrap();
    for l in logs::drain() { eprintln!("{} x{} {}", l.level, l.count, l.text.chars().take(1800).collect::<String>()); }
}
