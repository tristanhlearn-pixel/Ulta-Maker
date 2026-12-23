-- A small range for judging weapon handling on its own.
local look = require("look")
return { env = { sunElevation = 24, sunAzimuth = 60, sunColor = "#ffcf9e", clouds = 0.5, fog = 0.01, fogColor = "#b9c2c8", exposure = 0.7, aa = "fxaa", ambient = 1.1 }, build = function(world)
	look.bodycam()
	world.spawn({ name = "berm", model = geo.box(14, 5, 0.6), pos = vec3(0, 2.4, -14), material = "concrete", body = "static", tags = { "concrete" } })
	world.spawn({ name = "floor", model = geo.box(16, 0.4, 32), pos = vec3(0, -0.2, 0), material = "ash", body = "static" })
	world.spawn("player", { name = "player", pos = vec3(0, 0.05, 6) })
end }
