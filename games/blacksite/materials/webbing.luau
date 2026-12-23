return { rough = 0.9, reflectance = 0.25, surface = [[
	let f = smoothstep(1.8, 0.35, c.dist); let r = sin(c.uv.y * 1900.0) * f; let t = sin(c.uv.x * 900.0) * f; let n = fbm2(c.uv * 24.0, 4); s.albedo *= 0.95 + r * t * 0.22 + n * 0.35; s.albedo = mix(s.albedo, s.albedo * 1.9 + 0.012, smoothstep(0.6, 0.8, c.edge + n * 0.1) * 0.5); s.albedo *= mix(0.4, 1.0, smoothstep(0.2, 0.85, c.ao)); s.normal = normalize(s.normal + vec3<f32>(r, t, -r) * 0.10);
]] }
