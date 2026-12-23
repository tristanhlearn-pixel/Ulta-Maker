return {
	env = { preset = "morning", shadowDistance = 220, fog = 0.0007 },
	terrain = "land",
	build = function(world)
		local hero = world.spawn("hero", { name = "player", pos = world.ground:snap(vec3(0, 0, 0), 0.5) })
		world.camera.rig = world.rigs.third(hero, { distance = 5, height = 1.6 })
		world.spawn({ name = "sea", model = geo.plane(6000, 6000, { segs = 60 }), material = "water", pos = vec3(0, 0, 0) })
	end,
}
