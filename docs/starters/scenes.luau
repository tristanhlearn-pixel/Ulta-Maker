local env = require("env")
return {
	env = env.day,
	build = function(world)
		world.spawn({ name = "ground", model = geo.plane(60, 60), material = "#6d7467 rough=0.95", body = "static" })
		world.spawn({ name = "box", model = geo.box(1, 1, 1, { bevel = 0.04 }):masks(), material = "#c8743a rough=0.5", pos = vec3(0, 0.5, 0), body = "dynamic" })
		world.camera.pos = vec3(3, 2.2, 5)
		world.camera:lookAt(vec3(0, 0.6, 0))
	end,
}
