return {
	env = { preset = "day" },
	build = function(world)
		world.spawn({ name = "ground", model = geo.plane(60, 60, { segs = 20 }), material = "#7b8567 rough=0.95", body = "static" })
		world.spawn({ name = "cube", model = geo.box(1, 1, 1, { bevel = 0.04 }), material = "#c4552d rough=0.5", pos = vec3(0, 0.5, 0) })
		world.camera.rig = world.rigs.orbit(vec3(0, 0.6, 0), { distance = 6, speed = 12 })
	end,
}
