-- Spaceship hull: panels in several sizes, bolts, seams and small lights. `scale` is panels per metre, `accents` the share of coloured ones.
return { triplanar = false, uniforms = { base = "#8d949c", accent = "#d8702a", lights = "#7fe0ff", scale = 1, accents = 0.08 }, functions = [[
fn panel_at(q: vec2<f32>) -> vec4<f32> { // distance to the seam, random, size, light
	var cell = floor(q); var f = fract(q); var w = vec2<f32>(1.0); let r = hash21(cell);
	if r > 0.35 { let k = select(vec2<f32>(2.0, 1.0), vec2<f32>(1.0, 3.0), r > 0.7); let g = f * k; cell += floor(g) * 0.131; f = fract(g); w = 1.0 / k; }
	let e = min(f, 1.0 - f) * w; return vec4<f32>(min(e.x, e.y), hash21(cell + 3.7), min(w.x, w.y), step(0.93, hash21(cell + 9.1)) * step(length((f - 0.5) * w), 0.045));
}
]], surface = [[
	let a = abs(c.wnormal); let q = select(select(c.wpos.xy, c.wpos.xz, a.y > a.z), c.wpos.zy, a.x > max(a.y, a.z)) * scale * 1.6;
	let p = panel_at(q); let grime = fbm3u(c.wpos * 3.0, 4); let seam = smoothstep(0.016, 0.006, p.x);
	let trim = step(1.0 - accents, p.y); s.albedo = mix(base * (0.72 + p.y * 0.4), accent, trim) * (0.75 + grime * 0.35);
	s.albedo = mix(s.albedo, vec3<f32>(0.03), seam); s.metal = mix(0.75, 0.2, trim); s.rough = 0.32 + p.y * 0.25 + grime * 0.12 + seam * 0.3;
	s.emissive = lights * p.w * 5.0; s.ao *= 1.0 - seam * 0.6;
	s.albedo = mix(s.albedo, vec3<f32>(0.62), smoothstep(0.66, 0.85, c.edge + (grime - 0.5) * 0.4) * 0.6);
]] }
