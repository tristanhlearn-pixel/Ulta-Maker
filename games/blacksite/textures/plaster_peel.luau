-- Institutional two-coat paint peeling off plaster. alpha-free; the material tints upper and lower bands.
return { size = 2048, relief = 0.010, code = [[
	let big = tfbm(uv, 2.0, 6); let mid = tfbm(uv + 0.31, 7.0, 7); let n = tfbm(uv, 60.0, 4);
	let f = tfbm(uv + 0.6, 4.0, 7) + big * 0.35; let edge = 0.10;
	let paint = smoothstep(edge + 0.012, edge - 0.012, f + n * 0.03); let under = smoothstep(edge + 0.20, edge + 0.17, f + n * 0.05);
	let curl = smoothstep(0.05, 0.0, abs(f - edge + 0.018)) * paint;
	let fl = tcells(uv + vec2<f32>(mid, n) * 0.03, 26.0); let craze = smoothstep(0.03, 0.0, fl.y) * smoothstep(edge - 0.35, edge, f) * paint;
	s.height = sat(0.30 + under * 0.16 + paint * 0.16 + curl * 0.32 - craze * 0.22 + n * 0.05 + mid * 0.05);
	let bare = mix(srgb(0.44, 0.41, 0.37), srgb(0.60, 0.57, 0.52), sat(mid + 0.5 + n * 0.3)); let plas = mix(srgb(0.66, 0.63, 0.57), srgb(0.80, 0.78, 0.72), sat(n + 0.5));
	// Paint is stored near white so materials can colour it; metal channel marks where it survives.
	let grime = smoothstep(-0.1, 0.5, tfbm(vec2<f32>(uv.x, uv.y * 0.25), 16.0, 5) + big * 0.6);
	var c = mix(bare, plas, under); c = mix(c, vec3<f32>(0.80) * (0.94 + n * 0.08), paint); c *= 1.0 - grime * 0.35; c = mix(c, vec3<f32>(0.10), craze * 0.6);
	s.albedo = c; s.metal = paint; s.rough = mix(0.93, 0.48 + n * 0.12 + grime * 0.25, paint); s.ao = sat(0.72 + s.height * 0.45 - craze * 0.4);
]] }
