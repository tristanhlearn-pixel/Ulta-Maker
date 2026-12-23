-- A lit room with cover and targets. Replace the boxes with real models as you go.
return {
	env = { preset = "morning" },
	build = function(world)
		local r = rng(3)
		world.spawn({ name = "floor", model = geo.box(40, 0.4, 40), pos = vec3(0, -0.2, 0), material = "#6d6a64 rough=0.9", body = "static" })
		for i = 0, 3 do world.spawn({ name = "wall", model = geo.box(40, 5, 0.5, { bevel = 0.03 }), pos = quat(vec3(0, i * 90, 0)) * vec3(0, 2.5, -20), rot = vec3(0, i * 90, 0), material = "#8b877e rough=0.9", body = "static" }) end
		for i = 1, 14 do local s = vec3(r:range(1, 3), r:range(1, 2.4), r:range(1, 2)) world.spawn({ name = "cover", model = geo.box(s.x, s.y, s.z, { bevel = 0.04 }), pos = vec3(r:range(-16, 16), s.y / 2, r:range(-16, 10)), rot = vec3(0, r:range(0, 90), 0), material = "#5d6b70 rough=0.7", body = "static" }) end
		for i = 1, 8 do world.spawn("target", { name = "target", pos = vec3(r:range(-15, 15), 0, r:range(-17, 4)) }) end
		world.spawn("player", { name = "player", pos = vec3(0, 0.1, 16) })
	end,
}
