-- Wet asphalt. Rain rings in standing water, sheen everywhere else, lane paint worn by tyres.
return { texture = "asphalt", size = 4, rough = 1, uniforms = { wet = 0.62 }, functions = [[
fn rings(p: vec2<f32>, t: f32) -> vec2<f32> { var n = vec2<f32>(0.0); for (var k = 0; k < 2; k++) { let g = p * (2.6 + f32(k) * 1.7) + f32(k) * 7.3; let id = floor(g); let h = hash22(id + f32(k) * 13.0); let q = fract(g) - 0.5 - (h - 0.5) * 0.5; let life = fract(t * (0.9 + h.x * 0.5) + h.y); let r = length(q); let w = sin((r - life * 0.5) * 60.0) * smoothstep(0.06, 0.0, abs(r - life * 0.5)) * (1.0 - life) * smoothstep(0.5, 0.35, r); n += normalize(q + 1e-4) * w; } return n; }
]], surface = [[
	let p = c.wpos.xz; let g = fbm2(p * 0.13 + 2.0, 5) * 0.5 + 0.5 + (0.55 - s.height) * 0.30; let pool = smoothstep(1.0 - wet * 0.72, 1.05 - wet * 0.72, g); let damp = smoothstep(0.75 - wet * 0.72, 0.95 - wet * 0.72, g);
	s.albedo *= 1.0 - damp * 0.55; s.rough = mix(s.rough, 0.30, damp * 0.9); let r = rings(p, time); s.normal = normalize(mix(s.normal, c.wnormal, pool) + vec3<f32>(r.x, 0.0, r.y) * (0.05 + pool * 0.16) * smoothstep(45.0, 12.0, c.dist)); s.rough = mix(s.rough, 0.045, pool); s.albedo *= 1.0 - pool * 0.6; s.reflectance = 0.55;
]] }
