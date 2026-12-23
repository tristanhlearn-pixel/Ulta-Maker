return {
	env = { sunElevation = 50, sunAzimuth = 40, clouds = 0.3 },
	build = function(world)
		world.spawn({ name = "floor", model = geo.box(40, 1, 40), material = "#8b8a86 rough=0.9", pos = vec3(0, -0.5, 0), body = "static" })
		for i = -3, 3 do world.spawn({ name = "wall", model = geo.box(26, 2.4, 0.5, { bevel = 0.04 }), material = "#b9b2a3 rough=0.8", pos = vec3(if i % 2 == 0 then 6 else -6, 1.2, i * 4.5), body = "static" }) end
		world.spawn({ name = "ramp", model = geo.box(4, 0.3, 9), material = "#7c8b95", pos = vec3(16, 1, 0), rot = vec3(16, 0, 0), body = "static" })
		world.spawn({ name = "target", model = geo.sphere(0.4), material = "#ff5a3c glow=1.5", pos = vec3(-4, 0.5, -16) })
		for i = 1, 3 do world.spawn("human", { name = "npc" .. i, params = { vest = "#5a5340", detail = 0.022 }, pos = vec3(-6 + i * 3, 0.05, 17), body = "character", tags = { "npc" }, scripts = { "walker" } }) end
		world.after(0, function() world.navgrid = world.nav({ size = vec3(40, 12, 40), center = vec3(0, 4, 0) }) end)
		world.ui.set("hud", {
			{ text = "SECTOR 7", size = 30, left = 28, top = 22, shadow = true, color = "#f4efe2" },
			{ left = 28, bottom = 28, width = 260, height = 18, bg = "#00000088", radius = 9, border = 2, borderColor = "#ffffff55", value = 0.72, fill = "#e2463c", id = "health" },
			{ right = 28, bottom = 24, dir = "row", gap = 10, align = "end", children = { { text = "24", size = 46, id = "ammo", shadow = true }, { text = "/ 120", size = 22, color = "#cfcfcf" } } },
		})
		world.camera.pos = vec3(0, 30, 26)
		world.camera:lookAt(vec3(0, 0, 2))
	end,
}
