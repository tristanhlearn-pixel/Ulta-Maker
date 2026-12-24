-- A training hall with cover, lamps and moving targets. Change it freely.
return {
	env = { sky = "painted", top = "#27384f", horizon = "#8fa6bd", ground = "#3a3b40", sunElevation = 38, sunAzimuth = 130, sun = 0.9, sunColor = "#ffe2bd", clouds = 0.5, ambient = 0.9, fog = 0.004, fogColor = "#8b9bab", bloom = 0.2, exposure = 0.5 },
	build = function(world)
		local V, r = vec3, rng(3)
		world.spawn({ name = "floor", model = geo.box(44, 0.4, 44), pos = V(0, -0.2, 0), material = "concrete", set = { tint = "#6d7278" }, body = "static" })
		for i = 0, 3 do
			local q = quat(V(0, i * 90, 0))
			world.spawn({ name = "wall", model = geo.box(44, 6, 0.6, { bevel = 0.04 }), pos = q * V(0, 3, -22), rot = V(0, i * 90, 0), material = "scifi_panel", set = { scale = 0.36, accents = 0.05, base = "#79818a" }, body = "static" })
			world.spawn({ name = "trim", model = geo.box(43, 0.07, 0.05), pos = q * V(0, 4.4, -21.68), rot = V(0, i * 90, 0), material = if i % 2 == 0 then "#58dcff glow=4" else "#ff8a3d glow=4" })
			-- Pillars with a lamp each.
			for k = -1, 1 do
				local at = q * V(k * 13, 0, -20.4)
				world.spawn({ name = "pillar", model = geo.box(1.3, 6, 1.3, { bevel = 0.09, bevelSegs = 2 }):masks(), pos = at + V(0, 3, 0), rot = V(0, i * 90, 0), material = "painted_metal", set = { paint = "#39424c", rust = 0.05 }, body = "static" })
				if k ~= 0 then world.spawn({ name = "lamp", model = geo.box(0.5, 0.12, 0.12, { bevel = 0.03 }), pos = at + q * V(0, 3.4, 0.75), rot = V(0, i * 90, 0), material = "#ffe9c8 glow=5", light = { color = "#ffdcae", intensity = 5, range = 11 } }) end
			end
		end
		local paints = { "#c46a2b", "#2f6f8f", "#7d8288", "#8a7a3c" }
		for i = 1, 15 do
			local s = V(r:range(1.1, 2.6), r:range(1, 2.1), r:range(1.1, 1.9))
			local at = V(r:range(-17, 17), 0, r:range(-17, 9))
			local yaw = r:pick({ 0, 0, 90, r:range(-25, 25) })
			world.spawn("crate", { name = "cover", params = { w = s.x, h = s.y, d = s.z }, pos = at + V(0, s.y / 2 + 0.05, 0), rot = V(0, yaw, 0), set = { paint = r:pick(paints), rust = 0.2 }, body = "static" })
		end
		for i = 1, 8 do world.spawn("target", { name = "target", pos = V(r:range(-15, 15), 0, r:range(-17, 4)) }) end
		world.spawn("player", { name = "player", pos = V(0, 0.1, 17) })
	end,
}
