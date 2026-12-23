-- Moulded glass-filled nylon with fine stipple, scuffed pale on edges.
return { rough = 0.62, metal = 0, surface = [[
	let g = noise2(c.uv * 1100.0) * smoothstep(1.4, 0.35, c.dist); let sm = fbm2(c.uv * 18.0, 4); let e = smoothstep(0.60, 0.80, c.edge + sm * 0.12);
	s.albedo *= 1.0 + sm * 0.25; s.albedo = mix(s.albedo, s.albedo * 2.4 + 0.012, e * 0.6); s.rough = clamp(0.60 + sm * 0.18 + g * 0.10 - e * 0.10, 0.25, 0.95); s.normal = normalize(s.normal + vec3<f32>(g, g * 0.6, -g) * 0.055);
	let d = smoothstep(0.8, 0.35, c.ao); s.albedo = mix(s.albedo, vec3<f32>(0.060, 0.052, 0.041), d * 0.6); s.rough = mix(s.rough, 0.95, d);
]] }
