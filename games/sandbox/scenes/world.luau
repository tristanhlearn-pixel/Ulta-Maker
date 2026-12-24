return {
	env = { gi = false, sunElevation = 24, sunAzimuth = 128, clouds = 0.5, fog = 0.00042, fogColor = "#a9bccf", horizon = "#b9cbdb", shadowDistance = 260, sunColor = vec3(1, 0.88, 0.72) },
	terrain = "valley",
	build = function(world)
		world.spawn({ name = "lake", model = geo.plane(4000, 4000, { segs = 1 }), material = "water", pos = vec3(0, -7, 0), shadows = false })
		world.camera.pos = world.ground:snap(vec3(40, 0, 60), 3.2)
		world.camera:lookAt(vec3(400, 20, -700))
	end,
}
