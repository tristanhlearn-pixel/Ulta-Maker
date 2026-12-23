return { color = "#ffffff", rough = 0.72, surface = [[
	let n = fbm2(c.uv * 60.0, 4); let g = noise2(c.uv * 1200.0) * smoothstep(1.4, 0.3, c.dist); let sm = fbm2(c.uv * 9.0, 5); s.albedo *= 0.86 + n * 0.22 + sm * 0.35 + g * 0.05; let ch = smoothstep(0.30, 0.36, fbm2(c.uv * 26.0 + 4.0, 5)) + smoothstep(0.66, 0.80, c.edge + n * 0.1) * 0.7; s.albedo = mix(s.albedo, vec3<f32>(0.060, 0.058, 0.052), sat(ch) * 0.75); s.albedo *= mix(0.35, 1.0, smoothstep(0.2, 0.9, c.ao)); s.rough = 0.68 + n * 0.15; s.normal = normalize(s.normal + vec3<f32>(g, -g, g) * 0.05);
]] }
