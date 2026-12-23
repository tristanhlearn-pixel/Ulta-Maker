return {
	size = 4096, view = 3500,
	map = { res = 1024, erosion = 0.5, height = [[ h = ridged2(p * 0.0011, 7) * 260.0 * smoothstep(2000.0, 700.0, length(p)) + 14.0 - length(p) * 0.012; ]] },
	height = [[ h += fbm2(p * 0.05, 4) * 1.4; ]],
	layers = { { texture = "grass_ground", size = 5 }, { texture = "sand", size = 5, below = { 1, 3 } }, { texture = "rock_cliff", size = 12, slope = { 0.16, 0.34 }, triplanar = true }, { texture = "snow", size = 6, above = { 170, 200 }, slope = { 0.5, 0.3 } } },
	scatter = {
		{ model = "pine", density = 0.008, radius = 600, collide = true, scale = { 0.7, 1.4 }, rule = [[ k = step(4.0, h) * step(h, 160.0) * smoothstep(0.34, 0.2, slope) * smoothstep(-0.15, 0.25, fbm2(p * 0.008, 3)); ]] },
		{ model = "oak", density = 0.002, radius = 500, collide = true, rule = [[ k = step(4.0, h) * step(h, 60.0) * smoothstep(0.2, 0.1, slope); ]] },
		{ model = "boulder", density = 0.003, radius = 350, align = 1, sink = 0.2, collide = true, scale = { 0.4, 2.2 }, rule = [[ k = step(1.0, h); ]] },
		{ model = "grass_clump", density = 1.2, radius = 45, align = 0.7, rule = [[ k = step(3.0, h) * smoothstep(0.3, 0.15, slope); ]] },
	},
}
