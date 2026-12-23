-- Hospital-green dado below, cream above, with a painted line between.
return { texture = "plaster_peel", size = 3.4, triplanar = true, rough = 1, metal = 1, uniforms = { lower = "#6d7c70", upper = "#c4bfac", band = 1.45 }, surface = [[
	let paint = s.metal; s.metal = 0.0; let n = noise3(c.wpos * 3.0) * 0.012; let y = c.wpos.y + n; let k = smoothstep(band + 0.006, band - 0.006, y); let line = smoothstep(0.03, 0.024, abs(y - band - 0.05));
	s.albedo *= mix(vec3<f32>(1.0), mix(mix(upper, lower, k), vec3<f32>(0.12, 0.14, 0.13), line) * 1.15, paint); let big = fbm3(c.wpos * 0.5, 4); let low = smoothstep(0.9, 0.0, c.wpos.y + big); s.albedo *= 1.0 - low * 0.4; s.albedo *= mix(0.5, 1.0, smoothstep(0.2, 0.9, c.ao));
	let run = smoothstep(0.1, 0.42, fbm3(vec3<f32>(c.wpos.x * 1.6, c.wpos.y * 0.13, c.wpos.z * 1.6), 4)); s.albedo = mix(s.albedo, s.albedo * vec3<f32>(0.55, 0.46, 0.34), run * 0.7);
]] }
