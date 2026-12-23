return {
	size = 1024, view = 700, detail = 0.7,
	map = { res = 512, erosion = 0.25, height = [[ h = fbm2(p * 0.006, 5) * 16.0 + abs(p.x) * 0.02; ]] },
	height = [[ let path = smoothstep(9.0, 2.5, abs(p.x + sin(p.y * 0.05) * 3.0)); h += fbm2(p * 0.11, 5) * mix(0.95, 0.30, path) + fbm2(p * 0.9, 3) * 0.10; ]],
	layers = { { texture = "ash_ground", size = 2.6 }, { texture = "rock_cliff", size = 7, slope = { 0.42, 0.62 }, triplanar = true, tint = "#4a4846" } },
	scatter = {
		{ model = "snag", params = { seed = 1 }, density = 0.022, radius = 175, collide = true, scale = { 0.75, 1.25 }, rule = [[ k = smoothstep(2.2, 5.5, abs(p.x + sin(p.y * 0.05) * 3.0)); ]] },
		{ model = "snag", params = { seed = 2, radius = 0.15 }, density = 0.026, radius = 175, collide = true, scale = { 0.7, 1.2 }, rule = [[ k = smoothstep(2.2, 5.5, abs(p.x + sin(p.y * 0.05) * 3.0)); ]] },
		{ model = "snag", params = { seed = 3, radius = 0.10, height = 17 }, density = 0.030, radius = 150, collide = true, scale = { 0.6, 1.2 }, rule = [[ k = smoothstep(2.0, 5.0, abs(p.x + sin(p.y * 0.05) * 3.0)); ]] },
		{ model = "snag", params = { seed = 4, broken = true, radius = 0.24, limbs = 16 }, density = 0.009, radius = 150, collide = true, scale = { 0.7, 1.3 }, rule = [[ k = smoothstep(2.2, 5.5, abs(p.x + sin(p.y * 0.05) * 3.0)); ]] },
		{ model = "deadfall", params = { seed = 1 }, density = 0.012, radius = 110, align = 1, collide = true, scale = { 0.6, 1.3 }, rule = [[ k = smoothstep(1.6, 4.5, abs(p.x + sin(p.y * 0.05) * 3.0)); ]] },
		{ model = "deadfall", params = { seed = 2, length = 3, radius = 0.10 }, density = 0.022, radius = 90, align = 1, scale = { 0.5, 1.3 }, rule = [[ k = smoothstep(1.2, 4.0, abs(p.x + sin(p.y * 0.05) * 3.0)); ]] },
		{ model = "litter", params = { seed = 1 }, density = 0.8, radius = 15, align = 1, shadows = true, scale = { 0.7, 1.6 } },
		{ model = "litter", params = { seed = 2 }, density = 0.8, radius = 15, align = 1, shadows = true, scale = { 0.7, 1.8 } },
		{ model = "litter", params = { seed = 3, kind = "coal" }, density = 1.4, radius = 13, align = 1, shadows = false, scale = { 0.6, 1.7 } },
	},
}
