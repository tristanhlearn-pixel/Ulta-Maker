-- A cargo yard in the evening. Drones attack in waves.
return {
	env = { sky = "painted", top = "#2b3a5e", horizon = "#a9a3b4", ground = "#33343c", sunElevation = 30, sunAzimuth = 215, sun = 0.55, sunColor = "#ffd6ac", clouds = 0.3, ambient = 1.1, exposure = 1.0, shadowDistance = 70, bloom = 0.22, saturation = 1.05 },
	build = function(world)
		local V, r = vec3, rng(8)
		world.spawn({ name = "ground", model = geo.plane(90, 90, { segs = 20 }), material = "concrete", set = { tint = "#5d6167" }, body = "static" })
		local paints = { "#b5532a", "#2f6f8f", "#c29a3a", "#4f6b4a", "#7d8288" }
		for i = 1, 24 do
			local a, d = i * 2.39996, 7 + i * 1.15
			local at = V(math.cos(a) * d, 1.12, math.sin(a) * d)
			local yaw = r:pick({ 0, 90, 90, r:range(-20, 20) })
			world.spawn("container", { name = "container", pos = at, rot = V(0, yaw, 0), set = { paint = r:pick(paints), rust = 0.1 }, body = "static" })
			if i % 5 == 0 then world.spawn("container", { name = "container", pos = at + V(0, 2.2, 0), rot = V(0, yaw + r:range(-12, 12), 0), set = { paint = r:pick(paints), rust = 0.1 }, body = "static" }) end
		end
		-- Lamp posts light the yard in pools.
		for i = 0, 5 do
			local at = quat(V(0, i * 60 + 20, 0)) * V(0, 0, -11)
			world.spawn({ name = "post", model = geo.cylinder(0.07, 5, { segs = 16 }):move(V(0, 2.5, 0)) + geo.box(0.9, 0.08, 0.22, { bevel = 0.02 }):move(V(0, 5, 0)), pos = at, rot = V(0, i * 60, 0), material = "droid_frame", body = "static" })
			world.spawn({ name = "lamp", model = geo.box(0.8, 0.03, 0.16), pos = at + V(0, 4.94, 0), rot = V(0, i * 60, 0), material = "#ffe2b0 glow=6", children = { { name = "bulb", rot = V(-90, 0, 0), light = { type = "spot", color = "#ffd9a0", intensity = 30, range = 14, angle = 60, softness = 0.7 } } } })
		end
		local hero = world.spawn("hero", { name = "player", pos = V(0, 0.1, 0) })
		world.camera.rig = world.rigs.top(hero, { distance = 17, angle = 58 })
	end,
}
