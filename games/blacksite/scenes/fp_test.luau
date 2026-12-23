-- A stage for judging the first-person view on its own.
return { env = { sunElevation = 35, sunAzimuth = 120, clouds = 0.5 }, build = function(world)
	world.spawn({ name = "wall", model = geo.box(12, 5, 0.4), pos = vec3(0, 2, -7), material = "concrete" })
	world.spawn({ name = "floor", model = geo.box(12, 0.4, 16), pos = vec3(0, -0.2, 0), material = "floor" })
	world.camera.pos = vec3(0, 1.65, 2)
	local gun = world.spawn({ name = "gun", model = "rifle", parent = world.camera, pos = vec3(0.075, -0.125, -0.250), rot = vec3(0, 0, 0) })
	local arms = world.spawn({ name = "arms", model = "fp_arms", parent = gun })
	arms:part("magHand").visible = false
	world.camera.lens({ fov = 62, near = 0.02 })
end }
