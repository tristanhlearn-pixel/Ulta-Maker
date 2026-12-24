-- Flowing lava: a dark crust drifting on bright melt. `flow` is direction and speed.
return { space = "object", rough = 0.85, uniforms = { hot = "#ff5a10", flow = vec3(0.08, 0, 0.05), crust = 0.55, size = 1.2 }, surface = [[
	let q = c.pos / size - flow * time;
	let warp = vec3<f32>(noise3(q * 1.3 + time * 0.05), noise3(q * 1.3 + 9.0), noise3(q * 1.3 - 4.0));
	// Bright veins between drifting plates.
	let vein = 1.0 - abs(noise3(q * 1.5 + warp * 0.8)) * 2.4; let fine = 1.0 - abs(noise3(q * 4.0 + warp * 2.0)) * 2.6; let heat = fbm3u(q * 0.8 + 3.0, 3);
	let melt = smoothstep(crust, crust + 0.4, max(vein, fine * 0.72) * (0.55 + heat * 0.75));
	let rock = fbm3u(c.pos * 14.0, 3);
	s.albedo = mix(vec3<f32>(0.035, 0.028, 0.026) * (0.5 + rock), vec3<f32>(0.1, 0.02, 0.0), melt);
	s.emissive = (hot * melt * 2.6 + vec3<f32>(1.0, 0.75, 0.25) * pow(melt, 5.0) * 4.0) * (0.85 + 0.15 * sin(time * 1.3 + heat * 9.0));
	s.rough = mix(0.95, 0.35, melt); s.normal = normalize(s.normal + warp * 0.12 * (1.0 - melt));
]] }
