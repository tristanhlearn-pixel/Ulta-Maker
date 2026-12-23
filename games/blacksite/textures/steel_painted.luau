-- Painted steel plate: chips, scratches, bubbling rust and drips. Paint is near white for tinting; metal marks it.
return { size = 2048, relief = 0.006, code = [[
	let big = tfbm(uv, 3.0, 6); let mid = tfbm(uv + 0.31, 12.0, 6); let n = tfbm(uv, 80.0, 4);
	let r = tfbm(uv + 0.6, 6.0, 7) + tfbm(uv + 0.1, 30.0, 4) * 0.25; let rust = smoothstep(0.20, 0.27, r); let halo = smoothstep(0.08, 0.24, r) * (1.0 - rust);
	let sc = smoothstep(0.80, 0.90, tnoise(rot2(0.0) * vec2<f32>(uv.x * 0.0625, uv.y), 128.0) + n * 0.1) * smoothstep(0.05, 0.3, mid + 0.1); let bub = tcells(uv, 60.0); let bb = smoothstep(0.4, 0.1, bub.x) * halo;
	let peel = tnoise(uv, 180.0) * 0.02;
	s.height = sat(0.6 + peel + bb * 0.22 - rust * 0.22 + rust * n * 0.35 - sc * 0.12);
	let rc = mix(mix(srgb(0.24, 0.12, 0.07), srgb(0.47, 0.25, 0.12), sat(n + 0.5)), srgb(0.62, 0.36, 0.17), smoothstep(0.2, 0.5, mid + n * 0.4));
	let drip = smoothstep(0.15, 0.5, tfbm(vec2<f32>(uv.x, uv.y * 0.0625), 48.0, 4) + r * 0.6);
	var c = vec3<f32>(0.80) * (0.95 + n * 0.06) * (1.0 - smoothstep(0.0, 0.5, big + mid * 0.4) * 0.22); c = mix(c, srgb(0.50, 0.33, 0.20), (halo * 0.5 + drip * 0.25)); c = mix(c, rc, rust); c = mix(c, vec3<f32>(0.42), sc * (1.0 - rust) * 0.7);
	s.albedo = c; s.metal = sat((1.0 - rust) * (1.0 - sc * 0.8) - halo * 0.3); s.rough = mix(0.42 + mid * 0.18 + halo * 0.2, 0.92, rust); s.ao = 1.0 - rust * 0.25;
]] }
