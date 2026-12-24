-- Measuring grid for blocking out levels: bold lines every metre, fine ones every 10 cm.
return { rough = 0.85, uniforms = { tint = "#6b7480" }, functions = [[
fn grid_at(q: vec2<f32>, w: f32) -> f32 { let f = abs(fract(q - 0.5) - 0.5); let d = fwidth(q); let k = smoothstep(vec2<f32>(w) + d, vec2<f32>(w), f); return max(k.x, k.y) * sat(1.4 - max(d.x, d.y) * 2.0); }
]], surface = [[
	let a = abs(c.wnormal); let q = select(select(c.wpos.xy, c.wpos.xz, a.y > a.z), c.wpos.zy, a.x > max(a.y, a.z));
	let cell = floor(q); let check = abs((cell.x + cell.y) % 2.0);
	s.albedo = tint * (0.8 + check * 0.22); s.albedo = mix(s.albedo, tint * 1.35, grid_at(q * 10.0, 0.02) * 0.35); s.albedo = mix(s.albedo, vec3<f32>(0.92), grid_at(q, 0.012));
]] }
