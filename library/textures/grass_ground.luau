-- Short grass seen from above.
return { size = 1024, relief = 0.03, code = [[
	let n = tfbm(uv, 6.0, 6); let f = tfbm(uv.yx + 0.3, 48.0, 3);
	var blades = 0.0;
	for (var i = 0; i < 3; i++) { let q = rot2(f32(i) * 1.2) * (uv + tfbm(uv, 8.0, 2) * 0.01); blades = max(blades, pow(1.0 - abs(tnoise(vec2<f32>(uv.x, uv.y * 0.25 + f32(i) * 0.37), 96.0)), 6.0) * (0.6 + 0.4 * tnoise(uv + f32(i) * 0.2, 24.0))); }
	let bare = smoothstep(0.12, 0.42, n + f * 0.25);
	s.height = sat(0.35 + blades * 0.45 * (1.0 - bare) + n * 0.25 + f * 0.1);
	let g = mix(srgb(0.29, 0.31, 0.17), srgb(0.49, 0.49, 0.29), sat(blades * 0.7 + n * 0.6 + 0.2));
	let d = mix(srgb(0.27, 0.21, 0.14), srgb(0.42, 0.34, 0.23), sat(f + 0.5));
	s.albedo = mix(g, d, bare * 0.75) * (0.8 + s.height * 0.35); s.rough = 0.95; s.ao = 0.6 + s.height * 0.5;
]] }
