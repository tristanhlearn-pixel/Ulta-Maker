-- Projected stone with moss gathering on upward faces.
return { texture = "rock_cliff", size = 2.6, triplanar = true, rough = 1, uniforms = { moss = 0.55 }, surface = [[
	let up = smoothstep(0.45, 0.85, s.normal.y + noise3(c.wpos * 1.3) * 0.35 - 0.2 + c.ao * 0.1) * moss;
	s.albedo = mix(s.albedo, vec3<f32>(0.075, 0.105, 0.03) * (0.7 + 0.6 * noise3(c.wpos * 14.0)), up); s.rough = mix(s.rough, 1.0, up);
	s.albedo = mix(s.albedo, s.albedo * 1.35, smoothstep(0.6, 0.8, c.edge) * 0.6);
]] }
