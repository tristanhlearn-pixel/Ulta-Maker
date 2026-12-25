//! Makes pictures measurable: the names of things, a metre grid on the ground, and how bright it all is.
use super::{Engine, place, sheet};
use crate::env::MainCamera;
use crate::script::{self, world_api};
use bevy::prelude::*;
use image::{Rgba, RgbaImage};
use std::time::Duration;

#[derive(Clone, Copy, Default)]
pub struct Marks {
    pub names: bool,
    pub grid: bool,
}

/// How bright a picture is. Problems are told in words, as numbers alone are easily passed over.
pub fn light(im: &RgbaImage) -> String {
    let (mut sum, mut dark, mut blown, mut n) = (0u64, 0u32, 0u32, 0u32);
    for p in im.pixels().step_by(7) {
        let l = (p[0] as u32 * 54 + p[1] as u32 * 183 + p[2] as u32 * 19) / 256;
        sum += l as u64;
        dark += (l < 8) as u32;
        blown += (l > 250) as u32;
        n += 1;
    }
    let (mean, dark, blown) = (sum as f32 / n.max(1) as f32 / 255.0, dark * 100 / n.max(1), blown * 100 / n.max(1));
    let mut t = format!("brightness {mean:.2}, {dark}% black, {blown}% white");
    if mean < 0.07 { t += " - TOO DARK to make things out: raise `exposure` or add light" } else if dark > 45 { t += " - much of it is lost in black" }
    if blown > 12 { t += " - burnt out: lower `exposure`, `sun` or `glow`" }
    t
}

/// The grid is real geometry, so things in front of it hide it as they should.
pub fn begin(e: &mut Engine, m: Marks, at: Vec3) -> Result<(), String> {
    if !m.grid { return Ok(()); }
    let (x, z) = ((at.x / 10.0).round() * 10.0, (at.z / 10.0).round() * 10.0);
    let segs = if e.world().contains_resource::<crate::terrain::Terrain>() { 120 } else { 1 };
    script::exec(e.world(), &format!("(function()
	world.material('__grid', {{ unlit = true, fog = false, blend = 'alpha', side = 'double', depthBias = 200, surface = [[
		let q = c.wpos.xz; let w = max(fwidth(q), vec2<f32>(0.0001));
		let one = abs(fract(q + 0.5) - 0.5) / w; let five = abs(fract(q / 5.0 + 0.5) - 0.5) * 5.0 / w;
		let fade = saturate(1.6 - max(w.x, w.y) * 5.0);
		let a = max((1.0 - saturate(min(one.x, one.y) - 0.3)) * 0.45 * fade, (1.0 - saturate(min(five.x, five.y) - 0.7)) * 0.9);
		let ax = vec2<f32>(abs(q.x), abs(q.y)) / w;
		s.albedo = select(select(vec3<f32>(0.0, 1.0, 0.9), vec3<f32>(1.0, 0.1, 0.1), ax.y < 1.6), vec3<f32>(0.2, 0.35, 1.0), ax.x < 1.6);
		s.alpha = max(a, select(0.0, 1.0, min(ax.x, ax.y) < 1.6));
	]] }})
	local g = geo.plane(120, 120, {{ segs = {} }}):move(vec3({x}, 0, {z}))
	if world.ground then g:warp(function(p) return vec3(p.x, world.ground:height(p.x, p.z), p.z) end) end
	world.spawn({{ name = '__grid', model = g:move(vec3(0, 0.015, 0)), material = '__grid', shadows = false, floating = true }})
end)()", segs), Duration::from_secs(20))?;
    Ok(())
}

pub fn end(e: &mut Engine, m: Marks) {
    if m.grid { let _ = script::exec(e.world(), "(function() for _, e in world.all() do if e.name == '__grid' then e:destroy() end end end)()", Duration::from_secs(5)); }
}

/// Writes onto a picture just taken with the present camera.
pub fn draw(e: &mut Engine, m: Marks, im: &mut RgbaImage) {
    if !m.names && !m.grid { return; }
    let w = e.world();
    let Ok((cam, p)) = w.query_filtered::<(Entity, &Projection), With<MainCamera>>().single(w) else { return };
    let mut p = p.clone();
    p.update(im.width() as f32, im.height() as f32);
    let clip = p.get_clip_from_view();
    let at = world_api::world_tf(w, cam);
    let to = clip * Mat4::from(at.inverse());
    let eye: Vec3 = at.translation.into();
    let size = vec2(im.width() as f32, im.height() as f32);
    let spot = |q: Vec3| -> Option<Vec2> {
        let c = to * q.extend(1.0);
        if c.w <= 0.01 { return None; }
        let n = c.xy() / c.w;
        (n.abs().max_element() < 1.0).then(|| (n * vec2(0.5, -0.5) + 0.5) * size)
    };
    let things = place::gather(w);
    // What each thing that thinks is up to: its state, where it goes and whom it sees.
    let logic = script::exec(w, "world._logicMarks()", Duration::from_secs(5)).unwrap_or_default();
    let vec = |s: &str| { let v: Vec<f32> = s.split(',').filter_map(|x| x.parse().ok()).collect(); (v.len() == 3).then(|| vec3(v[0], v[1], v[2])) };
    let mut states = std::collections::HashMap::new();
    for l in logic.trim_matches('"').split(";;") {
        let f: Vec<&str> = l.split("||").collect();
        let (Some(id), 5) = (f[0].parse::<u64>().ok(), f.len()) else { continue };
        states.insert(id, f[1].to_string());
        let from = Entity::try_from_bits(id).filter(|e| w.get_entity(*e).is_ok()).map(|e| Vec3::from(world_api::world_tf(w, e).translation) + Vec3::Y * 0.6);
        for (to, color) in [(vec(f[2]), [90, 230, 110]), (vec(f[3]), if f[4] == "1" { [255, 60, 50] } else { [230, 150, 40] })] {
            if let (Some(a), Some(b)) = (from, to) && m.names { line(im, spot(a), spot(b + Vec3::Y * 0.6), color); }
        }
    }
    let mut used: Vec<[i32; 4]> = Vec::new();
    let mut put = |im: &mut RgbaImage, at: Vec2, text: &str, color: [u8; 3], pointer: bool| {
        let (tw, th) = sheet::extent(text);
        let (mut x, mut y) = (at.x as i32 - tw / 2, at.y as i32 - th - if pointer { 6 } else { 0 });
        x = x.clamp(0, (im.width() as i32 - tw).max(0));
        y = y.clamp(0, (im.height() as i32 - th).max(0));
        if used.iter().any(|u| x < u[2] && x + tw > u[0] && y < u[3] && y + th > u[1]) { return; }
        used.push([x - 1, y - 1, x + tw + 1, y + th + 1]);
        sheet::write(im, x, y, text, color);
        if pointer { for k in 0..5 { let (px, py) = (at.x as i32, y + th + k); if px >= 0 && py >= 0 && px < im.width() as i32 && py < im.height() as i32 { im.put_pixel(px as u32, py as u32, Rgba([color[0], color[1], color[2], 255])); } } }
    };
    if m.names {
        let mut l: Vec<(f32, usize, Vec2)> = Vec::new();
        for (i, t) in things.iter().enumerate() {
            // Things the camera stands in, or that fill the view, would only cover the rest.
            let c = (t.lo + t.hi) * 0.5;
            if (t.hi - t.lo).max_element() > 60.0 { continue; }
            let Some(s) = spot(c) else { continue };
            let d = c - eye;
            let far = d.length();
            let r = (t.hi - t.lo).length() * 0.5;
            if r / far < 0.006 { continue; }
            // Only what can be seen from here gets its name.
            if place::hides(&things, i, eye, c, far - r) && place::hides(&things, i, eye, c.with_y(t.hi.y - 0.02), far - r) { continue; }
            l.push((far, i, s));
        }
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, i, s) in l.into_iter().take(60) { let t = &things[i]; let s2 = states.get(&t.id).map_or(t.key.clone(), |x| format!("{} : {x}", t.key)); put(im, s, &s2, [255, 236, 120], true); }
    }
    if m.grid {
        let c = eye + Vec3::from(at.matrix3 * Vec3A::NEG_Z) * 15.0;
        let (cx, cz) = ((c.x / 5.0).round() as i32, (c.z / 5.0).round() as i32);
        let land = w.contains_resource::<crate::terrain::Terrain>();
        let mut l = Vec::new();
        for (i, j) in (-12..=12).flat_map(|i| (-12..=12).map(move |j| (i, j))) {
            let (x, z) = (((cx + i) * 5) as f32, ((cz + j) * 5) as f32);
            let y = if land { place::ground(w, vec3(x, 0.0, z)).unwrap_or(0.0) } else { 0.0 };
            let q = vec3(x, y, z);
            if let Some(s) = spot(q) && !place::hides(&things, usize::MAX, eye, q, q.distance(eye) - 0.1) { l.push((q.distance(eye), s, format!("{x:.0},{z:.0}"))); }
        }
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, s, t) in l.into_iter().take(40) { put(im, s, &t, [120, 255, 240], false); }
    }
}

fn line(im: &mut RgbaImage, a: Option<Vec2>, b: Option<Vec2>, color: [u8; 3]) {
    let (Some(a), Some(b)) = (a, b) else { return };
    let n = (b - a).length().ceil() as i32;
    for i in 0..=n {
        // Dashes, so it is not taken for a thing.
        if i / 8 % 3 == 2 { continue; }
        let p = a.lerp(b, i as f32 / n.max(1) as f32);
        for (dx, dy) in [(0, 0), (1, 0), (0, 1)] {
            let (x, y) = (p.x as i32 + dx, p.y as i32 + dy);
            if x >= 0 && y >= 0 && x < im.width() as i32 && y < im.height() as i32 { im.put_pixel(x as u32, y as u32, Rgba([color[0], color[1], color[2], 255])); }
        }
    }
}
