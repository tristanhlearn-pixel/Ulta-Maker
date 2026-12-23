return {
	env = { preset = "dusk" },
	build = function(world)
		local r = rng(8)
		world.spawn({ name = "ground", model = geo.plane(80, 80, { segs = 20 }), material = "#6e6a5a rough=0.95", body = "static" })
		for i = 1, 26 do local h = r:range(1, 3) world.spawn({ name = "block", model = geo.box(r:range(1, 4), h, r:range(1, 4), { bevel = 0.05 }), pos = vec3(r:range(-30, 30), h / 2, r:range(-30, 30)), material = "#4f5a66 rough=0.8", body = "static" }) end
		local hero = world.spawn("hero", { name = "player", pos = vec3(0, 0.1, 0) })
		world.camera.rig = world.rigs.top(hero, { distance = 19, angle = 58 })
	end,
}
