-- One flooded crossroads at 2 a.m. Every light on the street comes from something you can see.
local waves = require("waves")
return {
	env = { sky = "#0d1222", sun = 0.02, sunElevation = 62, sunAzimuth = 30, sunColor = "#8fb0ff", ambient = 1.0, fog = 0.010, fogColor = "#141b33", exposure = 2.0, contrast = 1.12, saturation = 1.12, bloom = 0.32, ao = 1, reflections = true, aa = "taa", vignette = 0.35, chroma = 0.12, grain = 0.02, shadowDistance = 60, cascades = 2 },
	build = function(world)
		local V, r = vec3, rng(21)
		world.spawn({ name = "street", model = geo.box(90, 0.4, 90, { segs = V(30, 1, 30) }), pos = V(0, -0.2, 0), material = "street", body = "static" })
		-- Four corner blocks: raised pavement, towers behind, shops and clutter along the kerb.
		local tints = { "#ff2f6e", "#22d3ff", "#ffb02e", "#9b5cff", "#3dffa2" } local sign = 0
		for bi, c in { V(-1, 0, -1), V(1, 0, -1), V(-1, 0, 1), V(1, 0, 1) } do
			local mid = c * 24.9 world.spawn({ name = "pavement", model = geo.box(37, 0.3, 37, { bevel = 0.03, segs = V(18, 1, 18) }), pos = mid + V(0, 0.0, 0), material = "sidewalk", body = "static" })
			for side = 0, 1 do local x = 10.2 + r:range(0, 1.2)
				while x < 43 do
					local w, d, h = r:range(6.5, 10), r:range(8, 11), r:range(13, 30) local p = if side == 0 then V(c.x * (x + w / 2), 0, c.z * (10.4 + d / 2)) else V(c.x * (10.4 + d / 2), 0, c.z * (x + w / 2)) if side == 1 and x < 20 then x += w + 0.4 continue end
					local sz = if side == 0 then V(w, h, d) else V(d, h, w)
					local g = geo.box(sz.x, sz.y, sz.z, { bevel = 0.05 }):uv("box", { size = 1 }) local bandH = 3.4
					world.spawn({ name = "tower", model = g:uv("transform", { scale = vec2(1 / 11, 1 / 19), offset = vec2(r:next(), r:next()) }), pos = p + V(0, h / 2, 0), material = "facade", body = "static" })
					-- Lit shopfront and a sign facing the street.
					local face = if side == 0 then V(0, 0, -c.z) else V(-c.x, 0, 0) local front = p + face * (if side == 0 then sz.z else sz.x) / 2 local yaw = face:yaw() local tint = r:pick(tints) sign += 1
					local shop = geo.merge({ geo.box(w * 0.86, 2.7, 0.10, { bevel = 0.02 }):mat("#0c0e12 rough=0.3"), geo.box(w * 0.80, 1.9, 0.05):move(V(0, -0.1, -0.06)):mat(r:pick({ "#ffd9a6 glow=1.1", "#a9dcff glow=0.9", "#ffc2dc glow=0.9" })), geo.box(w * 0.9, 0.14, 1.0, { bevel = 0.02 }):move(V(0, 1.5, -0.45)):mat("#1a1d22 rough=0.5") }) for m = -2, 2 do shop = shop + geo.box(0.07, 2.6, 0.14, { bevel = 0.01 }):move(V(m * w * 0.2, 0, -0.08)):mat("#15181d rough=0.4") end
					world.spawn({ name = "shop", model = shop, pos = front + V(0, 1.55, 0), rot = V(0, yaw, 0) })
					local sw = math.min(w * 0.72, 5.2) local vertical = r:chance(0.35) local s = world.spawn({ name = "neon", model = geo.box(sw, sw * 0.3125, 0.14, { bevel = 0.02 }):mat("#0b0c0f rough=0.4") + geo.plane(sw * 0.98, sw * 0.30):rotate(V(-90, 0, 0)):uv("fit"):rotate(V(0, 0, 0)):move(V(0, 0, -0.08)):mat("neon_" .. sign % 10), pos = front + face * (if vertical then 0.9 else 0.35) + V(0, if vertical then 6.4 else 3.95, 0), rot = V(0, yaw, if vertical then 90 else 0), light = { type = "point", color = tint, intensity = 30, range = 24, radius = 0.5 } }) s:set("tint", tint) s:set("bad", if r:chance(0.25) then 1 else 0)
					if r:chance(0.7) then world.spawn("clutter", { name = "ac", params = { kind = "ac", seed = sign }, pos = p + V(r:range(-1.5, 1.5), h, r:range(-1.5, 1.5)) }) end
					x += w + 0.4
				end
			end
			world.spawn("streetlight", { name = "streetlight", params = { color = if bi % 2 == 0 then "#ffcf94" else "#d7ecff" }, pos = V(c.x * 7.2, 0.15, c.z * 7.2), rot = V(0, if c.x < 0 then 0 else 180, 0), body = "static" })
			world.spawn({ name = "lamp", pos = V(c.x * 5.1, 5.9, c.z * 7.2), rot = V(-90, 0, 0), light = { type = "spot", color = if bi % 2 == 0 then "#ffc587" else "#cfe6ff", intensity = 120, range = 24, angle = 62, softness = 0.8, shadows = true, shafts = true } })
			for i, k in { "vending", "dumpster", "bin", "crates", "hydrant", "bin" } do local along = 9.5 + i * 4.2 + r:range(-1, 1) local onX = i % 2 == 0 world.spawn("clutter", { name = k, params = { kind = k, seed = bi * 10 + i }, pos = if onX then V(c.x * along, 0.15, c.z * 9.5) else V(c.x * 9.5, 0.15, c.z * along), rot = V(0, (if onX then (if c.z < 0 then 180 else 0) else (if c.x < 0 then -90 else 90)) + r:range(-6, 6), 0), body = if k == "bin" or k == "crates" then { type = "dynamic", mass = 18 } else "static", tags = { "prop" } }) end
			for i = 0, 5 do world.spawn("clutter", { name = "bollard", params = { kind = "bollard" }, pos = V(c.x * (6.8 + i * 1.5), 0.15, c.z * 6.65), body = "static" }) end
		end
		-- Lane paint, abandoned cars, steam from the drains.
		for i = -5, 5 do for a = 0, 1 do local q = if a == 0 then V(i * 7, 0.006, 0) else V(0, 0.006, i * 7) if math.abs(i) > 1 then world.spawn({ name = "lane", model = geo.plane(if a == 0 then 3 else 0.16, if a == 0 then 0.16 else 3), pos = q, material = "#b9b4a2 rough=0.6 alpha=0.55", shadows = false }) end end end
		for s = 0, 3 do for i = -3, 3 do world.spawn({ name = "crossing", model = geo.plane(0.55, 2.6), pos = quat(V(0, s * 90, 0)) * V(i * 1.25, 0.007, -7.6), rot = V(0, s * 90, 0), material = "#c9c6bb rough=0.6 alpha=0.75", shadows = false }) end end
		-- Guidance strips set into the kerb and lanes: they draw the street in light.
		for s = 0, 3 do local q = quat(V(0, s * 90, 0)) for _, sd in { -1, 1 } do world.spawn({ name = "strip", model = geo.box(0.09, 0.05, 33, { bevel = 0.01 }), pos = q * V(sd * 6.28, 0.02, -23.3), rot = V(0, s * 90, 0), material = "#21cfff glow=4", shadows = false }) for k = 0, 2 do world.spawn({ name = "strip light", pos = q * V(sd * 5.9, 0.5, -11 - k * 11), light = { color = "#2fb8ff", intensity = 2.2, range = 8, radius = 0.3 } }) end end world.spawn({ name = "stop", model = geo.box(11.6, 0.03, 0.14, { bevel = 0.008 }), pos = q * V(0, 0.012, -9.7), rot = V(0, s * 90, 0), material = "#ff5a2a glow=1.3", shadows = false }) end
		local hub = world.spawn({ name = "hub", model = geo.merge({ geo.torus(3.1, 0.035, { segs = 90, sides = 8 }):scale(V(1, 0.5, 1)), geo.torus(2.5, 0.02, { segs = 90, sides = 8 }):scale(V(1, 0.5, 1)) }), pos = V(0, 0.015, 0), material = "#8f5bff glow=5", shadows = false, light = { color = "#8f5bff", intensity = 7, range = 12, radius = 0.5 } })
		for i, q in { { -4.4, -14, 4 }, { 4.5, -23, 183 }, { 18, -4.2, 96 }, { -20, 4.3, -84 }, { 4.3, 15, -12 }, { -4.5, 23, 171 }, { -13, -4.2, 78 }, { 13.5, 4.4, -112 } } do world.spawn("car", { name = "car", params = { seed = i, color = ({ "#7a1f2b", "#23344f", "#c9c4b8", "#1b1d20", "#a8741d", "#2d4b3f", "#5b5f66", "#4a1f55" })[i], wreck = i % 3 == 0 }, pos = V(q[1], 0, q[2]), rot = V(0, q[3], 0), body = "static", tags = { "car" } }) end
		for _, q in { V(-5.2, 0, -10.5), V(5.3, 0, 11), V(11, 0, -5.2), V(-10, 0, 5.3) } do world.fx("steam", { pos = q }) world.spawn({ name = "drain", model = geo.box(0.9, 0.02, 0.5, { bevel = 0.004 }), pos = q + V(0, 0.01, 0), material = "#0a0b0c metal=0.8 rough=0.5" }) end
		local hero = world.spawn("hero", { name = "player", pos = V(0, 0.05, 2) })
		world.camera.rig = world.rigs.top(hero, { distance = 18.5, angle = 54, look = 0.36, lookMax = 5.5, smooth = 6 }) world.camera.lens({ fov = 46 })
		world.fx("rain", { pos = V(0, 0, 0), parent = hero }) world.sound("rain", { loop = true, volume = 0.5, fade = 1 }) world.sound("pulse", { loop = true, volume = 0.55, fade = 3 })
		print(world.bakeLight({ samples = 192, boost = 1.5, volumes = { { center = V(0, 4, 0), size = V(88, 8, 88), cell = 2 } }, probes = { { center = V(0, 3, 0), size = V(60, 14, 60) } }, probeSize = 128 }))
		world.after(0.2, function() world.grid = world.nav({ center = V(0, 1.2, 0), size = V(84, 3, 84), cell = 0.5, radius = 0.4 }) waves.start(world, hero) end)
	end,
}
