-- Dark machined metal for joints, pistons and mechanisms.
return { color = "#2b2e33", metal = 0.9, rough = 0.38, surface = [[
	let n = fbm2u(c.uv * 30.0, 3); let e = smoothstep(0.62, 0.8, c.edge + (n - 0.5) * 0.2);
	s.albedo = mix(s.albedo * (0.8 + n * 0.4), vec3<f32>(0.42, 0.42, 0.43), e * 0.6); s.rough = mix(0.34 + n * 0.18, 0.26, e) + (1.0 - c.ao) * 0.25;
]] }
