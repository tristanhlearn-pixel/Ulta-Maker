//! What a frame costs and where the time goes, in words an agent can act on.
use super::{Out, Reply};
use crate::app::{Engine, TICK};
use crate::env::EnvState;
use crate::script::{self, Owned, assets, world_api::ModelRef};
use bevy::diagnostic::DiagnosticsStore;
use bevy::prelude::*;
use std::collections::HashMap;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

pub fn report(e: &mut Engine, size: UVec2, r: &mut Reply) -> Out {
    // Everything has to be compiled and at rest before the clock starts.
    let _ = e.capture(size, 1)?;
    script::SPENT.store(0, Relaxed);
    let t = Instant::now();
    const LOGIC: u32 = 60;
    for _ in 0..LOGIC { e.frame(TICK); }
    let logic = t.elapsed().as_secs_f64() * 1e3 / LOGIC as f64;
    let scripts = script::SPENT.swap(0, Relaxed) as f64 / 1e6 / LOGIC as f64;
    e.set_rendering(true);
    let soft = e.world().resource::<EnvState>().fast;
    let n = if soft { 6 } else { 90 };
    // The first ones still carry the change of size.
    for _ in 0..4 { e.frame(TICK); }
    let t = Instant::now();
    for _ in 0..n { e.frame(TICK); }
    let frame = t.elapsed().as_secs_f64() * 1e3 / n as f64;
    e.set_rendering(false);

    let w = e.world();
    let gpu = w.get_resource::<bevy::render::renderer::RenderAdapterInfo>().map_or(String::new(), |i| format!("{} ({:?})", i.name, i.backend));
    r.line(format!("{:.1} ms per frame at {}x{} ({:.0} fps) on {gpu}{}", frame, size.x, size.y, 1000.0 / frame, if soft { ". This machine has no graphics card, so only compare these numbers with each other" } else { "" }));
    r.line(format!("game without drawing: {logic:.2} ms, of which scripts {scripts:.2} ms"));
    let (mut passes, mut stats): (Vec<(String, f64)>, HashMap<String, f64>) = (vec![], HashMap::new());
    if let Some(d) = w.get_resource::<DiagnosticsStore>() {
        for d in d.iter() {
            let p = d.path().as_str();
            let Some(v) = d.average().or(d.value()) else { continue };
            let Some(p) = p.strip_prefix("render/") else { continue };
            if let Some(n) = p.strip_suffix("/elapsed_gpu") { passes.push((n.into(), v)); } else if let Some((_, k)) = p.rsplit_once('/') { *stats.entry(k.into()).or_default() += v; }
        }
    }
    passes.sort_by(|a, b| b.1.total_cmp(&a.1));
    let all: f64 = passes.iter().map(|p| p.1).sum();
    if !passes.is_empty() { r.line(format!("graphics card {all:.1} ms: {}", passes.iter().take(10).filter(|p| p.1 > all * 0.01).map(|(n, v)| format!("{} {v:.1}", n.replace('_', " "))).collect::<Vec<_>>().join(", "))); }
    let drawn = stats.get("clipper_primitives_out").or(stats.get("clipper_invocations")).copied();
    if let Some(v) = drawn { r.line(format!("triangles drawn in all passes: {:.0} thousand", v / 1e3)); }

    let mut kinds: HashMap<String, (usize, usize)> = HashMap::new();
    for (m, v) in w.query_filtered::<(&ModelRef, &InheritedVisibility), With<Owned>>().iter(w) {
        if !v.get() { continue; }
        let x = kinds.entry(m.id.split('?').next().unwrap_or("").into()).or_insert((0, m.model.geo.tri_count()));
        x.0 += 1;
    }
    let mut heavy: Vec<(String, usize, usize)> = kinds.into_iter().map(|(n, (k, t))| (if n.starts_with("inline") { "shapes made in code".into() } else { n }, k, t)).collect();
    heavy.sort_by_key(|x| std::cmp::Reverse(x.1 * x.2));
    let total: usize = heavy.iter().map(|x| x.1 * x.2).sum();
    r.line(format!("models: {} things, {:.0} thousand triangles at full detail; most: {}", heavy.iter().map(|x| x.1).sum::<usize>(), total as f64 / 1e3, heavy.iter().take(5).map(|(n, k, t)| format!("{n} {k} x {t}")).collect::<Vec<_>>().join(", ")));
    let mut mats = std::collections::HashSet::new();
    w.query::<&MeshMaterial3d<crate::mat::SolidMat>>().iter(w).for_each(|m| { mats.insert(m.0.id().untyped()); });
    w.query::<&MeshMaterial3d<crate::mat::WarpMat>>().iter(w).for_each(|m| { mats.insert(m.0.id().untyped()); });
    let (mut lamps, mut cast, mut points) = (0, 0, 0);
    for l in w.query::<&PointLight>().iter(w) { lamps += 1; if l.shadow_maps_enabled { cast += 1; points += 1; } }
    for l in w.query::<&SpotLight>().iter(w) { lamps += 1; cast += l.shadow_maps_enabled as usize; }
    r.line(format!("materials in use: {}; lamps: {lamps}, {cast} with shadows", mats.len()));
    if let Some(t) = crate::live::stats(w) { r.line(t); }
    if let Some(t) = crate::terrain::stats(w) { r.line(t); }
    let tex: usize = w.resource::<assets::Assets_>().textures.values().map(|t| t.size.x as usize * t.size.y as usize * 4 * 4 / 3 * [&t.albedo, &t.normal, &t.orm, &t.emissive].iter().filter(|x| x.is_some()).count()).sum();
    if tex > 0 { r.line(format!("textures: {:.0} MB", tex as f64 / 1e6)); }

    let env = w.resource::<EnvState>().env.clone();
    let mut tips = Vec::new();
    let share = |n: &str| passes.iter().filter(|p| p.0.contains(n)).map(|p| p.1).sum::<f64>() / all.max(1e-6);
    if share("shadow") > 0.3 { tips.push(if cast > 3 { format!("Shadows take {:.0} % of the drawing. Give `shadows = true` only to the lamps where it shows", share("shadow") * 100.0) } else { format!("Shadows take {:.0} % of the drawing. Lower `shadowDistance` ({:.0}) or `cascades`, or set `shadows = false` on small things", share("shadow") * 100.0, env.shadow_distance) }); }
    if points > 2 { tips.push(format!("{points} point lamps cast shadows, and each draws the scene six times. Spot lamps draw it once")); }
    if share("transparent") > 0.3 { tips.push("See-through surfaces and effects take much of the time. Fewer, denser particles and smaller ones near the camera help most".into()); }
    if share("ssao") + share("gtao") > 0.2 { tips.push("Ambient occlusion is a large part; `ao = 0` where darkness in corners does not matter".into()); }
    if scripts > 4.0 { tips.push(format!("Scripts take {scripts:.1} ms. Move decisions from `update` to `world.every(0.2, ...)`, and avoid `world.all` and `world.near` for every entity in every frame")); }
    if logic - scripts > 6.0 { tips.push("Physics and animation take most of the game's time. Use simple shapes (`box`, `capsule`) instead of `mesh` and `hulls` for moving bodies, and let far ones sleep".into()); }
    if mats.len() > 400 { tips.push(format!("{} different materials keep things from being drawn together. `e:set` makes a copy each time; use it only where it shows", mats.len())); }
    if let Some((n, k, t)) = heavy.first() && k * t > 3_000_000 { tips.push(format!("\"{n}\" alone is {:.1} million triangles. Give it `lodScale` below 1 or a `cull` distance, or place it with terrain `scatter`", (k * t) as f64 / 1e6)); }
    if tex > 2_000_000_000 { tips.push("Textures need over 2 GB; 1024 is enough for most surfaces".into()); }
    if tips.is_empty() { r.line("Nothing stands out; this is balanced."); } else { for t in tips { r.line(format!("- {t}")); } }
    Ok(())
}
