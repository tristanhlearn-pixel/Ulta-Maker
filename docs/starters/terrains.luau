-- Hills with grass, dirt paths and rocky slopes, 2 km across. Use it with `terrain = "<name>"` in a scene.
return {
	size = 2048, detail = 1, view = 3000,
	map = { res = 512, erosion = 0.4, height = [[
		let hills = fbm2(p * 0.0018, 5) * 70.0;
		let peaks = ridged2(p * 0.0011, 6) * 160.0 * smoothstep(250.0, 900.0, length(p));
		h = (hills + peaks) * smoothstep(20.0, 160.0, length(p));
	]] },
	height = [[ h += fbm2(p * 0.05, 4) * 0.9; ]],
	layers = {
		{ texture = "grass_ground", size = 5 },
		{ texture = "dirt", size = 4, rule = "smoothstep(0.25, 0.6, noise2(c.wpos.xz * 0.02) + brk * 0.6) * 0.8" },
		{ texture = "rock_cliff", size = 12, slope = { 0.13, 0.3 }, triplanar = true },
	},
}
