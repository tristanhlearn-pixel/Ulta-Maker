return {
	env = { sunElevation = 38, sunAzimuth = 60, clouds = 0.45, fog = 0.006 },
	build = function(world)
		world.spawn({ name = "ground", model = geo.plane(60, 60), material = "#6d7a5c rough=0.95", body = "static" })
		local r = rng(4)
		for i = 1, 14 do
			world.spawn("crate", { pos = vec3(r:range(-1.6, 1.6), 0.6 + i * 1.05, r:range(-1.2, 1.2)), rot = vec3(0, r:range(0, 90), 0), body = { type = "dynamic", shape = "box" }, tags = { "crate" } })
		end
		world.spawn("valve", { pos = vec3(-3.2, 1.6, 0), rot = vec3(25, 20, 0) })
		world.camera.pos = vec3(5.5, 3.2, 7.5)
		world.camera:lookAt(vec3(-0.4, 1.4, 0))
	end,
}
