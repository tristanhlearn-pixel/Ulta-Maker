-- Synthetic suede palms and ripstop backs, dusty at the seams.
return { color = "#ffffff", rough = 0.85, subsurface = 0.05, surface = [[
	let q = c.uv; let f = smoothstep(1.4, 0.3, c.dist); let weave = noise2(q * 1700.0) * f; let n = fbm2(q * 70.0, 4); let sm = fbm2(q * 14.0, 4);
	s.albedo = mix(vec3<f32>(0.085, 0.078, 0.062), vec3<f32>(0.135, 0.120, 0.092), sat(0.5 + sm + n * 0.5)) * (1.0 + weave * 0.16);
	s.albedo = mix(s.albedo, vec3<f32>(0.24, 0.215, 0.17), smoothstep(0.58, 0.78, c.edge + n * 0.1) * 0.55); s.albedo *= mix(0.42, 1.0, smoothstep(0.25, 0.85, c.ao)); s.rough = 0.86 + n * 0.12; s.normal = normalize(s.normal + vec3<f32>(weave, -weave, n * 0.6) * 0.09);
]] }
