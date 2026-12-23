-- Inside: entry tunnel, ward corridor, then the machine hall with low sun through broken factory windows.
local K, look = require("kit"), require("look")
return {
	env = { sky = "painted", top = "#8fa3b3", horizon = "#e6e2da", ground = "#5d5a55", clouds = 0.35, sunElevation = 29, sunAzimuth = 82, sun = 1.5, sunColor = "#ffd2a0", sunSoftness = 0.6, ambient = 1.0, shadowDistance = 70, cascades = 3, exposure = 1.5, contrast = 1.12, fog = 0.004, fogColor = "#8d9296", fogSun = 0.2, bloom = 0.2, ao = 1, aa = "taa", chroma = 0, vignette = 0, grain = 0 },
	build = function(world)
		look.bodycam({ bulge = 0.17, sat = 0.80 })
		local r = rng(5) local V = vec3
		-- Entry tunnel: bare concrete, z 2 .. -14.
		K.slab(V(0, -0.15, -6), V(3.6, 0.3, 16.4), "floor") K.slab(V(0, 3.15, -6), V(3.6, 0.3, 16.4), "concrete")
		K.wall(V(-1.8, 0, 2), V(-1.8, 0, -14), {}) K.wall(V(1.8, 0, -14), V(1.8, 0, 2), {}) K.wall(V(-1.8, 0, 2.1), V(1.8, 0, 2.1), {})
		K.pipe({ V(-1.45, 2.72, 1.8), V(-1.45, 2.72, -13.8) }, 0.075) K.pipe({ V(-1.45, 2.50, 1.8), V(-1.45, 2.50, -13.8) }, 0.045, "rust") K.pipe({ V(1.50, 2.80, 1.8), V(1.50, 2.80, -9), V(1.50, 0.2, -9) }, 0.035, "rust")
		-- Ward corridor: peeling plaster, side rooms open to daylight on the right. z -14 .. -42.
		K.slab(V(3, -0.15, -28), V(10.6, 0.3, 28), "floor") K.slab(V(3, 3.35, -28), V(10.6, 0.3, 28), "plaster")
		K.wall(V(-1.8, 0, -14), V(-1.8, 0, -42), { h = 3.2, mat = "plaster" })
		K.wall(V(8, 0, -14.1), V(1.8, 0, -14.1), { h = 3.2, mat = "plaster" })
		local doors = {} for i = 0, 3 do table.insert(doors, { at = 3.6 + i * 7, w = 1.25, h = 2.25 }) end
		K.wall(V(1.8, 0, -14), V(1.8, 0, -42), { h = 3.2, mat = "plaster", openings = doors, t = 0.22 })
		local wins = {} for i = 0, 3 do table.insert(wins, { at = 3.6 + i * 7, w = 3.0, h = 1.7, y = 0.95 }) end
		K.wall(V(8, 0, -14), V(8, 0, -42), { h = 3.2, mat = "plaster", openings = wins, t = 0.34 })
		for i = 0, 3 do
			local z = -17.6 - i * 7
			world.spawn({ name = "window", model = K.window(3.0, 1.7, 6, 3, 20 + i, 0.5), pos = V(8, 1.8, z), rot = V(0, 90, 0) })
			if i < 3 then K.wall(V(1.9, 0, z - 3.5), V(8, 0, z - 3.5), { h = 3.2, mat = "plaster", t = 0.18 }) end
			local jamb = geo.merge({ geo.box(0.08, 2.29, 0.30, { bevel = 0.006 }):move(V(-0.64, 1.145, 0)), geo.box(0.08, 2.29, 0.30, { bevel = 0.006 }):move(V(0.64, 1.145, 0)), geo.box(1.36, 0.08, 0.30, { bevel = 0.006 }):move(V(0, 2.27, 0)) }):mat("painted_steel") world.spawn({ name = "door frame", model = jamb, pos = V(1.8, 0, z), rot = V(0, 90, 0), tags = { "metal" } })
			if i % 2 == 0 then world.spawn({ name = "door", model = (geo.box(1.18, 2.2, 0.045, { bevel = 0.004 }) + geo.box(0.42, 0.34, 0.052, { bevel = 0.004 }):move(V(0, 0.55, 0))):move(V(0.59, 1.1, 0)):mat("painted_steel"), pos = V(1.95, 0.01, z - 0.60), rot = V(0, 16 + i * 20, 0), body = "static", tags = { "metal" } }) end
		end
		K.pipe({ V(-1.45, 3.0, -14.2), V(-1.45, 3.0, -41.8) }, 0.06) K.pipe({ V(-1.2, 3.05, -14.2), V(-1.2, 3.05, -41.8) }, 0.03, "rust")
		-- Machine hall. z -42 .. -78, 22 m wide, 11 m high.
		K.slab(V(0, -0.15, -60), V(22.6, 0.3, 36.6), "floor", "hall floor")
		K.wall(V(-11, 0, -42), V(-1.7, 0, -42), { h = 11, mat = "brick", t = 0.45 }) K.wall(V(-1.7, 0, -42), V(1.7, 0, -42), { h = 11, mat = "brick", t = 0.45, openings = { { at = 1.7, w = 2.6, h = 2.9 } } }) K.wall(V(1.7, 0, -42), V(11, 0, -42), { h = 11, mat = "brick", t = 0.45 })
		K.wall(V(-11, 0, -42), V(-11, 0, -78), { h = 11, mat = "brick", t = 0.45 })
		K.wall(V(-11, 0, -78), V(11, 0, -78), { h = 11, mat = "brick", t = 0.45, openings = { { at = 14, w = 3.2, h = 3.2 } } })
		local tall = {} for i = 0, 5 do table.insert(tall, { at = 3 + i * 6, w = 4.2, h = 5.2, y = 3.6 }) end
		K.wall(V(11, 0, -42), V(11, 0, -78), { h = 11, mat = "brick", t = 0.45, openings = tall })
		for i = 0, 5 do world.spawn({ name = "window", model = K.window(4.2, 5.2, 7, 8, 40 + i, if i == 2 then 0.75 else 0.42), pos = V(11, 6.2, -45 - i * 6), rot = V(0, 90, 0) }) end
		-- Roof with two collapsed bays.
		for i = 0, 11 do local z = -43.5 - i * 3 for k = 0, 3 do if not ((i == 5 or i == 6) and k == 1) and not (i == 9 and k == 2) then K.slab(V(-8.3 + k * 5.55, 11.15, z), V(5.5, 0.22, 2.96), "concrete", "roof") end end end
		for i = 0, 5 do local z = -45 - i * 6 for _, x in { -6.2, 6.2 } do local w = (i == 2 and x < 0) or (i == 3 and x > 0) world.spawn("column", { name = "column", params = { h = 9.8, wreck = if w then 1 else 0, seed = i }, pos = V(x, 0, z), rot = V(0, if x < 0 then 0 else 180, 0), body = "static", tags = { "concrete" } }) end world.spawn("truss", { name = "truss", params = { span = 21.8 }, pos = V(0, 9.85, z) }) end
		-- Plant and clutter that makes the firefight readable: cover every four to six metres.
		for i, z in { -50, -57, -64 } do world.spawn("tank", { name = "tank", params = { color = if i == 2 then "#7b6a55" else "#6d7a74" }, pos = V(-8.4, 0, z), rot = V(0, i * 70, 0), body = "static", tags = { "metal" } }) end
		K.pipe({ V(-8.4, 5.7, -50), V(-8.4, 7.6, -50), V(-8.4, 7.6, -76), V(-10.6, 7.6, -76) }, 0.11, "painted_steel") K.pipe({ V(-7.2, 3.7, -57), V(-6.2, 3.7, -57), V(-6.2, 8.6, -57), V(10.4, 8.6, -57) }, 0.09, "rust") K.pipe({ V(-10.6, 1.2, -43), V(-10.6, 1.2, -77) }, 0.13, "rust") K.pipe({ V(-10.6, 1.6, -43), V(-10.6, 1.6, -77) }, 0.08)
		for i = 1, 11 do local c = r:pick({ "#3f5a66", "#6e4a2f", "#54603f", "#7d6b33" }) local g = r:pick({ V(3.8, 0, -49), V(-3.6, 0, -61), V(7.8, 0, -70) }) + r:inCircle(1.5) local lie = r:chance(0.25) world.spawn("barrel", { name = "barrel", params = { seed = i, color = c }, pos = g + V(0, if lie then 0.29 else 0, 0), rot = if lie then V(90, r:range(0, 360), 0) else V(0, r:range(0, 360), 0), body = { type = "dynamic", mass = 24 }, tags = { "metal" } }) end
		for i, q in { { 1.6, -53.5, 12 }, { 2.4, -54.1, -8, 0.82 }, { -2.6, -56.2, 40 }, { 4.6, -60.4, 5 }, { 5.8, -60.6, 0 }, { 5.1, -60.5, 9, 0.82 }, { -1.2, -66.4, 24 }, { 2.6, -71.0, -14 }, { 0.2, -74.0, 60 } } do world.spawn("crate_wood", { name = "crate", params = { seed = i, w = r:range(0.95, 1.3) }, pos = V(q[1], q[4] or 0, q[2]), rot = V(0, q[3], 0), body = "static", tags = { "wood" } }) end
		for i, q in { { -4.6, -58.6, 1.9, 0.9 }, { 2.4, -66.5, 1.2, 0.45 }, { 9.6, -52, 1.3, 0.6 }, { -9.6, -72, 1.6, 0.8 }, { 0.9, -46.2, 0.7, 0.25 }, { -1.3, -24, 0.7, 0.28 }, { 5.6, -33, 0.9, 0.35 } } do world.spawn("rubble_pile", { name = "rubble", params = { seed = i, r = q[3], h = q[4] }, pos = V(q[1], -0.02, q[2]), body = "static", tags = { "concrete" } }) end
		for i = 1, 46 do local s = r:range(0.03, 0.13) local z = r:range(-13, -77) local w = if z > -42 then 1.4 else 9.5 world.spawn({ name = "chunk", model = geo.hull({ V(-1, 0, -0.6) * s, V(1, 0.1, -0.8) * s, V(0.8, 0, 0.9) * s, V(-0.7, 0.05, 0.8) * s, V(0.1, 0.9, 0.1) * s, V(-0.5, 0.7, -0.4) * s }):flat():uv("box"):mat(if r:chance(0.3) then "brick" else "concrete"), pos = V(r:range(-w, w), 0, z), rot = V(0, r:range(0, 360), 0) }) end
		-- Practical lights still running off the emergency circuit.
		for i, q in { { 0, 3.0, -3, true }, { 0, 3.0, -10, false }, { 0, 3.2, -24, false }, { 0, 3.2, -38, true } } do local l = world.spawn("lamp_cage", { name = "lamp", params = { on = q[4] }, pos = V(q[1], q[2], q[3]) }) if q[4] then l:light({ color = "#ffc888", intensity = 2.4, range = 11, radius = 0.05, shadows = true }) end end
		world.spawn({ name = "exit glow", pos = V(3, 2.6, -79.4), light = { color = "#a8c8ff", intensity = 9, range = 14, shadows = false } })
		world.fogBox({ center = V(0, 5.5, -60), size = V(22, 11, 36), density = 0.055, light = 1.0 }) world.fogBox({ center = V(4.9, 1.6, -28), size = V(6.2, 3.2, 28), density = 0.07 })
		print(world.bakeLight({ samples = 384, volumes = { { center = V(0, 1.5, -6), size = V(3.6, 3, 16), cell = 0.6 }, { center = V(3.1, 1.6, -28), size = V(9.8, 3.2, 28), cell = 0.55 }, { center = V(0, 5.5, -60), size = V(22, 11, 36), cell = 1.0 } }, probes = { { center = V(0, 1.6, -6), size = V(3.6, 3, 16) }, { center = V(0, 1.7, -28), size = V(3.6, 3.2, 28) }, { center = V(4.9, 1.7, -28), size = V(6.2, 3.2, 28) }, { center = V(0, 4, -52), size = V(22, 11, 18) }, { center = V(0, 4, -69), size = V(22, 11, 18) } } }))
		world.spawn("player", { name = "player", pos = V(0, 0.05, 0.5) })
	end,
}
