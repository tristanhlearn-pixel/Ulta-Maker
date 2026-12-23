return { texture = "steel_painted", size = 1.8, triplanar = true, rough = 1, metal = 1, uniforms = { paint = "#5a6b63" }, average = "#80807a", surface = [[
	let pt = s.metal; s.albedo = mix(vec3<f32>(luma(s.albedo)), s.albedo, mix(0.6, 1.0, pt)); let raw = smoothstep(0.70, 0.84, c.edge + (noise3(c.wpos * 26.0) * 0.12 + noise3(c.wpos * 5.0) * 0.08) * smoothstep(0.54, 0.66, c.edge));
	s.albedo *= mix(vec3<f32>(1.0), paint * 1.25, pt); s.metal = 0.0; s.albedo = mix(s.albedo, vec3<f32>(0.40, 0.38, 0.36), raw * pt); s.metal = raw * pt * 0.9; s.rough = mix(s.rough, 0.38, raw * pt);
	let dirt = smoothstep(0.85, 0.3, c.ao + noise3(c.wpos * 9.0) * 0.12); s.albedo = mix(s.albedo, vec3<f32>(0.055, 0.042, 0.03), dirt * 0.75); s.rough = mix(s.rough, 0.95, dirt); let up = smoothstep(0.75, 1.0, s.normal.y) * smoothstep(-0.2, 0.3, noise3(c.wpos * 2.0)); s.albedo = mix(s.albedo, vec3<f32>(0.36, 0.33, 0.28), up * 0.5); s.rough = mix(s.rough, 1.0, up * 0.7);
]] }
