return {
	size = 4096, detail = 1, view = 5000,
	map = { res = 1024, erosion = 0.5, height = [[
		let q = p * 0.00055;
		let ridge = ridged2(q + vec2<f32>(fbm2(q * 2.0, 3), fbm2(q * 2.0 + 5.0, 3)) * 0.35, 7);
		let edge = smoothstep(500.0, 1900.0, length(p));
		let plain = fbm2(p * 0.0016, 5) * 26.0;
		h = mix(plain, ridge * 620.0 - 60.0, edge * 0.9 + 0.05) - 14.0 * exp(-pow(length(p - vec2<f32>(220.0, -260.0)) / 260.0, 2.0)) * 2.2;
	]] },
	height = [[ let r = smoothstep(40.0, 180.0, h); h += fbm2(p * 0.02, 5) * mix(1.6, 9.0, r) + fbm2(p * 0.16, 3) * mix(0.12, 0.9, r); ]],
	layers = {
		{ texture = "grass_ground", size = 5 },
		{ texture = "dirt", size = 4, rule = "smoothstep(0.1, 0.5, noise2(c.wpos.xz * 0.02) + brk * 0.8) * 0.9 + (1.0 - smoothstep(-9.0, -5.0, h))" },
		{ texture = "rock_cliff", size = 14, slope = { 0.13, 0.3 }, triplanar = true },
		{ texture = "snow", size = 8, above = { 230, 320 }, rule = "1.0 - smoothstep(0.35, 0.6, slope)" },
	},
	scatter = {
		{ model = "pine", density = 0.012, radius = 900, cell = 90, scale = { 0.6, 1.25 }, collide = true, rule = [[ k = smoothstep(-0.12, 0.25, fbm2(p * 0.006, 4)) * smoothstep(0.36, 0.2, slope) * smoothstep(-5.0, -1.0, h) * smoothstep(240.0, 170.0, h); size = 0.75 + 0.5 * noise2(p * 0.02); ]] },
		{ model = "oak", density = 0.003, radius = 600, cell = 90, scale = { 0.8, 1.3 }, collide = true, rule = [[ k = smoothstep(0.1, -0.15, fbm2(p * 0.006, 4)) * smoothstep(0.2, 0.08, slope) * smoothstep(-5.0, -2.0, h) * smoothstep(60.0, 20.0, h); ]] },
		{ model = "boulder", density = 0.004, radius = 420, scale = { 0.3, 1.9 }, align = 0.6, collide = true, rule = [[ k = 0.12 + smoothstep(0.12, 0.35, slope) * 0.8; size = 0.3 + r2.y * r2.y * 1.8; ]] },
		{ model = "bush", density = 0.02, radius = 160, rule = [[ k = smoothstep(0.0, 0.4, fbm2(p * 0.03, 3)) * smoothstep(0.25, 0.1, slope) * step(-5.0, h); ]] },
		{ model = "grass_clump", density = 1.5, radius = 60, cell = 15, scale = { 0.7, 1.5 }, align = 0.7, rule = [[ k = smoothstep(-0.35, 0.15, fbm2(p * 0.05, 3)) * smoothstep(0.3, 0.15, slope) * smoothstep(-6.0, -4.0, h) * smoothstep(200.0, 150.0, h); ]] },
	},
}
