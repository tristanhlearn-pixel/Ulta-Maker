-- Phosphate-finished steel and anodised aluminium: near black, worn silver on edges, oily fingerprints.
return { rough = 0.42, metal = 1, color = "#ffffff", average = "#202020", surface = [[
	let lp = c.uv; let n = fbm2(lp * 60.0, 4); let g = noise2(lp * 900.0) * smoothstep(1.6, 0.4, c.dist); let sm = fbm2(lp * 14.0 + 4.0, 4);
	let wear = smoothstep(0.80, 0.97, c.edge + n * 0.10 + sm * 0.05); let rub = smoothstep(0.60, 0.90, c.edge + n * 0.05);
	s.albedo = s.albedo * vec3<f32>(0.026, 0.027, 0.029) * (1.0 + sm * 0.4 + g * 0.10); s.albedo = mix(s.albedo, vec3<f32>(0.060, 0.060, 0.062), rub * 0.6); s.albedo = mix(s.albedo, vec3<f32>(0.25, 0.24, 0.23), wear * 0.6);
	s.metal = mix(0.25, 0.9, wear); s.rough = clamp(0.54 + sm * 0.20 + g * 0.05 - rub * 0.12 - wear * 0.08, 0.16, 0.9);
	let d = smoothstep(0.75, 0.35, c.ao + n * 0.15); s.albedo = mix(s.albedo, vec3<f32>(0.045, 0.040, 0.033), d * 0.7); s.rough = mix(s.rough, 0.85, d * 0.7); s.normal = normalize(s.normal + vec3<f32>(g, -g, g * 0.5) * 0.02);
]] }
