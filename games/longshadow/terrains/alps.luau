-- A glacial valley running north to south between two eroded ranges, with a lake on its floor.
return {
	size = 4096, view = 4200, detail = 0.8,
	map = { res = 1024, erosion = 0.7, seed = 5, height = [[
		let q = p + vec2<f32>(fbm2(p * 0.0012, 5), fbm2(p * 0.0012 + 7.0, 5)) * 260.0; let ax = abs(q.x + sin(q.y * 0.0013) * 210.0); let wall = smoothstep(240.0, 1250.0, ax);
		let ridge = ridged2(q * 0.00105, 8); let hills = fbm2(q * 0.0034, 6); h = 9.0 + hills * 17.0 + wall * (150.0 + ridge * 560.0) + smoothstep(120.0, 420.0, ax) * (34.0 + hills * 46.0);
		h -= smoothstep(300.0, 90.0, length((p - vec2<f32>(-60.0, -520.0)) * vec2<f32>(1.0, 0.55))) * 34.0; h += smoothstep(1500.0, 2000.0, abs(p.y)) * (110.0 + ridge * 300.0); h = max(h, -24.0); ]] },
	height = [[ let rough = smoothstep(40.0, 180.0, h); h += fbm2(p * 0.035, 5) * mix(1.4, 9.0, rough) + ridged2(p * 0.022, 5) * 7.0 * rough + fbm2(p * 0.22, 4) * 0.32; ]],
	layers = {
		{ texture = "meadow", size = 3.2, tint = "#f2f4e4" },
		{ texture = "sand", size = 4, below = { 1.2, 3.2 }, tint = "#b8b09c" },
		{ texture = "alpine_rock", size = 13, slope = { 0.20, 0.36 }, triplanar = true },
		{ texture = "snow", size = 7, rule = "smoothstep(0.42, 0.62, smoothstep(170.0, 330.0, h) + fbm2(c.wpos.xz * 0.013, 6) * 0.55 + fbm2(c.wpos.xz * 0.11, 4) * 0.25) * smoothstep(0.60, 0.34, slope + fbm2(c.wpos.xz * 0.05, 4) * 0.22)" },
	},
	scatter = {
		{ model = "pine", params = { seed = 1 }, density = 0.0085, radius = 1100, collide = true, scale = { 0.75, 1.5 }, rule = [[ k = step(4.5, h) * smoothstep(235.0, 170.0, h) * smoothstep(0.40, 0.24, slope) * smoothstep(-0.02, 0.22, fbm2(p * 0.0046, 4) + smoothstep(25.0, 90.0, h) * 0.22); ]] },
		{ model = "pine", params = { seed = 2 }, density = 0.0085, radius = 1000, collide = true, scale = { 0.6, 1.3 }, rule = [[ k = step(4.5, h) * smoothstep(235.0, 170.0, h) * smoothstep(0.40, 0.24, slope) * smoothstep(-0.02, 0.22, fbm2(p * 0.0046, 4) + smoothstep(25.0, 90.0, h) * 0.22); ]] },
		{ model = "crag", params = { seed = 1 }, density = 0.0022, radius = 520, align = 0.8, sink = 0.25, collide = true, scale = { 0.35, 2.6 }, rule = [[ k = step(0.5, h) * (0.35 + smoothstep(0.15, 0.4, slope) * 2.0); ]] },
		{ model = "crag", params = { seed = 2 }, density = 0.020, radius = 110, align = 1, sink = 0.2, scale = { 0.08, 0.35 }, rule = [[ k = step(0.2, h) * (0.4 + smoothstep(3.5, 1.0, h) * 3.0); ]] },
		{ model = "bush", density = 0.010, radius = 160, align = 0.4, scale = { 0.5, 1.2 }, rule = [[ k = step(3.5, h) * step(h, 170.0) * smoothstep(0.3, 0.15, slope) * smoothstep(0.0, 0.3, noise2(p * 0.05)); ]] },
		{ model = "tuft", params = { seed = 1 }, density = 5.5, radius = 34, align = 0.6, shadows = false, scale = { 0.6, 1.5 }, rule = [[ k = step(3.0, h) * smoothstep(210.0, 150.0, h) * smoothstep(0.34, 0.18, slope) * smoothstep(-0.35, 0.1, fbm2(p * 0.05, 3)); ]] },
		{ model = "tuft", params = { seed = 2, flower = true }, density = 0.55, radius = 46, align = 0.5, shadows = false, scale = { 0.7, 1.3 }, rule = [[ k = step(3.5, h) * step(h, 120.0) * smoothstep(0.22, 0.10, slope) * smoothstep(0.05, 0.35, fbm2(p * 0.03 + 5.0, 3)); ]] },
	},
}
