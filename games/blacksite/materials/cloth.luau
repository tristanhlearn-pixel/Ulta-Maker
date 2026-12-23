return { color = "#ffffff", rough = 0.94, reflectance = 0.22, surface = [[
	let q = c.uv; let f = smoothstep(1.4, 0.3, c.dist); let tw = sin((q.x + q.y) * 2100.0) * f; let n = fbm2(q * 40.0, 4); let sm = fbm2(q * 4.0, 5); s.albedo *= 0.86 + tw * 0.07 + n * 0.20 + sm * 0.40; s.albedo = mix(s.albedo, s.albedo * 1.5 + 0.01, smoothstep(0.56, 0.80, c.edge + n * 0.08) * 0.6);
	let mud = smoothstep(0.55, 0.0, c.wpos.y * 0.0 + (0.45 - sm) ) ; s.albedo = mix(s.albedo, vec3<f32>(0.052, 0.048, 0.043), smoothstep(0.12, 0.42, sm) * 0.45); s.albedo *= mix(0.30, 1.0, smoothstep(0.2, 0.9, c.ao)); s.normal = normalize(s.normal + vec3<f32>(tw, tw, n) * 0.06);
]] }
