-- Approach: a pine forest three weeks after the fire, at sunrise.
local look = require("look")
return {
	env = {
		sky = "painted", top = "#9fb0bd", horizon = "#dfe3e4", ground = "#6b6a68", clouds = 0.25, cloudColor = "#e8e9ea",
		sunElevation = 9, sunAzimuth = 52, sun = 0.95, sunColor = "#ffb47a", sunSoftness = 1.5, ambient = 1.35, shadowDistance = 60, cascades = 3,
		fog = 0.017, fogColor = "#c3cbd0", fogSun = 0.9, exposure = 1.25, contrast = 1.16, saturation = 0.9, bloom = 0.16, ao = 1, aa = "taa", chroma = 0, vignette = 0, grain = 0,
	},
	terrain = "burnt",
	build = function(world)
		look.bodycam()
		local function at(x, z) return world.ground:snap(vec3(x, 0, z), 0.02) end
		local function path(z) return -math.sin(z * 0.05) * 3 end
		local route = {} for i = 1, 14 do local z = -8 - i * 9 table.insert(route, at(path(z), z)) end
		local p = world.spawn("player", { name = "player", pos = at(path(0) + 0.6, 0) })
		world.spawn("mate", { name = "Kestrel", pos = at(path(-3) - 1.5, -3.2), scripts = { squad = { route = route, offset = vec3(-1.3, 0, 0), lead = 7 } } })
		world.spawn("mate", { name = "Wren", params = { seed = 7, cloth = "#4a4d47", gear = "#7c705a" }, pos = at(path(-9) + 3.4, -9), scripts = { squad = { route = route, offset = vec3(2.6, 0, 0), lead = 13 } } })
		for i, q in { { -4, -58, { vec3(0, 0, 0), vec3(7, 0, -3) } }, { 6, -64, { vec3(0, 0, 0), vec3(-3, 0, 6) } }, { 1, -72 }, { -9, -84, { vec3(0, 0, 0), vec3(5, 0, 5) } } } do
			world.spawn("hostile", { name = "hostile" .. i, pos = at(q[1], q[2]), rot = vec3(0, 180, 0), scripts = { hostile = { route = q[3] or false, skill = 0.35 + i * 0.05 } } })
		end
		local air = world.fx("ash_air", { pos = p.pos + vec3(0, 3, 0) }) world.onUpdate(function() air:move(p.pos + vec3(0, 3, 0)) end)
		world.sound("forest_air", { loop = true, volume = 0.5, fade = 2 })
	end,
}
