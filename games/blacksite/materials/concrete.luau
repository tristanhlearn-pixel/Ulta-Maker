return { texture = "concrete_wall", size = 4, triplanar = true, rough = 1, metal = 0, surface = [[
	// Ground splash, soot under ceilings, and edges knocked down to aggregate.
	let n = fbm3(c.wpos * 0.8, 4); let low = smoothstep(1.1, 0.0, c.wpos.y + n * 0.8); s.albedo *= 1.0 - low * 0.35; s.albedo = mix(s.albedo, vec3<f32>(0.10, 0.09, 0.055) * (0.6 + n), low * smoothstep(0.0, 0.3, n) * 0.3);
	s.albedo = mix(s.albedo, vec3<f32>(0.33, 0.31, 0.28), smoothstep(0.62, 0.78, c.edge + noise3(c.wpos * 22.0) * 0.18) * 0.6); s.albedo *= mix(0.55, 1.0, smoothstep(0.2, 0.85, c.ao));
	let wet = smoothstep(0.12, 0.34, fbm3(vec3<f32>(c.wpos.x * 0.5, c.wpos.y * 0.09, c.wpos.z * 0.5) + 7.0, 4)) * smoothstep(0.9, 0.4, abs(s.normal.y)); s.albedo *= 1.0 - wet * 0.45; s.rough = mix(s.rough, 0.28, wet * 0.75);
]] }
