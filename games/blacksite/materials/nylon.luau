-- 500D Cordura: visible weave up close, sun-faded crowns, soot and mud in the creases.
return { color = "#ffffff", rough = 0.88, reflectance = 0.28, surface = [[
	let q = c.uv; let f = smoothstep(1.8, 0.35, c.dist); let w = sin(q.x * 1500.0) * sin(q.y * 1500.0) * f; let n = fbm2(q * 34.0, 4); let sm = fbm2(q * 5.0 + 3.0, 5); let wear = smoothstep(0.55, 0.80, c.edge + n * 0.12);
	s.albedo *= 0.86 + w * 0.10 + n * 0.22 + sm * 0.45; s.albedo = mix(s.albedo, s.albedo * 1.35 + 0.018, wear * 0.7); let soot = smoothstep(0.0, 0.42, sm + (0.7 - c.ao) * 0.7); s.albedo = mix(s.albedo, s.albedo * vec3<f32>(0.42, 0.40, 0.38), soot * 0.65); s.albedo *= mix(0.32, 1.0, smoothstep(0.2, 0.9, c.ao));
	s.rough = 0.86 + n * 0.1; s.normal = normalize(s.normal + vec3<f32>(w, -w, n * 0.7) * 0.07);
]] }
