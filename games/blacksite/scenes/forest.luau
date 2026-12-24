-- Approach: a pine forest three weeks after the fire, at sunrise.
local look, hud, K = require("look"), require("hud"), require("kit")
return {
	env = { gi = false,
		sky = "painted", top = "#9fb0bd", horizon = "#dfe3e4", ground = "#6b6a68", clouds = 0.25, cloudColor = "#e8e9ea",
		sunElevation = 9, sunAzimuth = 52, sun = 0.95, sunColor = "#ffb47a", sunSoftness = 1.5, ambient = 1.35, shadowDistance = 60, cascades = 3,
		fog = 0.017, fogColor = "#c3cbd0", fogSun = 0.9, exposure = 1.25, contrast = 1.16, saturation = 0.9, bloom = 0.16, ao = 1, aa = "taa", chroma = 0, vignette = 0, grain = 0,
	},
	terrain = "burnt",
	build = function(world)
		world.grid = nil look.bodycam()
		local function at(x, z) return world.ground:snap(vec3(x, 0, z), 0.02) end
		local function path(z) return -math.sin(z * 0.05) * 3 end
		local route = {} for i = 1, 14 do local z = -8 - i * 9 table.insert(route, at(path(z), z)) end
		local p = world.spawn("player", { name = "player", pos = at(path(0) + 0.6, 0) })
		world.spawn("mate", { name = "Kestrel", pos = at(path(-3) - 1.5, -3.2), scripts = { squad = { route = route, offset = vec3(-1.3, 0, 0), lead = 7 } } })
		world.spawn("mate", { name = "Wren", params = { seed = 7, cloth = "#4a4d47", gear = "#7c705a" }, pos = at(path(-9) + 3.4, -9), scripts = { squad = { route = route, offset = vec3(2.6, 0, 0), lead = 13 } } })
		for i, q in { { -4, -58, { vec3(0, 0, 0), vec3(7, 0, -3) } }, { 6, -64, { vec3(0, 0, 0), vec3(-3, 0, 6) } }, { 1, -72 }, { -9, -84, { vec3(0, 0, 0), vec3(5, 0, 5) } } } do
			world.spawn("hostile", { name = "hostile" .. i, pos = at(q[1], q[2]), rot = vec3(0, 180, 0), scripts = { hostile = { route = q[3] or false, skill = 0.35 + i * 0.05 } } })
		end
		-- Site 9: a portal cut into the hillside where the path ends.
		local door = at(path(-136), -136) local g = world.ground g:flatten(door + vec3(0, 0, 4), 9, 9)
		local y = door.y local function block(w, h, d, x, yy, z, m) world.spawn({ name = "portal", model = geo.box(w, h, d, { bevel = 0.03, segs = vec3(2, 2, 2) }):mat(m or "concrete"), pos = door + vec3(x, yy, z), body = "static", tags = { "concrete" } }) end
		block(3.2, 5.6, 9, -3.6, 2.4, -4) block(3.2, 5.6, 9, 3.6, 2.4, -4) block(10.4, 1.5, 9.4, 0, 4.3, -4) block(5, 5, 0.6, 0, 1.8, -8.2) block(4.4, 0.4, 14, 0, -0.17, -1.5, "floor")
		for _, x in { -1, 1 } do for i = 0, 3 do block(0.7, 3.4 - i * 0.65, 2.4, x * (2.6 + i * 1.35), 1.1 - i * 0.3, 1.6 + i * 1.6) end world.spawn({ name = "blast door", model = (geo.box(1.5, 3.3, 0.22, { bevel = 0.02 }) + geo.box(1.2, 0.18, 0.30, { bevel = 0.02 }):move(vec3(0, 0.7, 0)) + geo.box(1.2, 0.18, 0.30, { bevel = 0.02 }):move(vec3(0, -0.7, 0)) + geo.torus(0.20, 0.022):rotate(vec3(90, 0, 0)):move(vec3(0, 0, 0.20))):mat("painted_steel"), pos = door + vec3(x * 1.75, 1.65, 0.1), rot = vec3(0, x * -62, 0), body = "static", tags = { "metal" } }) end
		world.spawn({ name = "sign", model = geo.box(1.5, 0.94, 0.03, { bevel = 0.004 }):uv("fit"):mat("sign_site"), pos = door + vec3(0, 4.25, 0.74) }) world.spawn("lamp_cage", { name = "lamp", pos = door + vec3(0, 3.52, -2.2), light = { color = "#ffc17a", intensity = 2.2, range = 10, shadows = true } })
		for i, q in { { -5.5, -52 }, { 4.2, -60 }, { -1.5, -78 }, { 7, -80 }, { -4, -100 }, { 3.5, -112 } } do world.spawn("rubble_pile", { name = "ruin", params = { seed = 20 + i, r = 1.5, h = 0.7 }, pos = at(q[1] + path(q[2]), q[2]) - vec3(0, 0.1, 0), body = "static", tags = { "concrete" } }) if i % 2 == 0 then local c = at(q[1] + path(q[2]), q[2] - 1.4) world.spawn({ name = "ruin wall", model = geo.box(3.4, 1.7, 0.4, { bevel = 0.02, segs = vec3(4, 3, 1) }):subtract(geo.ico(0.9, 2):roughen({ amp = 0.2, scale = 0.3 }):move(vec3(1.5, 1.0, 0))):mat("brick"), pos = c + vec3(0, 0.6, 0), rot = vec3(0, i * 31, 2), body = "static", tags = { "concrete" } }) end end
		for i, q in { { 3, -118 }, { -4.5, -124 } } do world.spawn("hostile", { name = "sentry" .. i, params = { seed = 9 + i }, pos = at(q[1] + path(q[2]), q[2]), rot = vec3(0, 180, 0), scripts = { hostile = { skill = 0.6 } } }) end
		world.spawn({ name = "entry", pos = door + vec3(0, 1.4, -3.4), body = { type = "sensor", shape = { box = vec3(4, 3, 2) } }, onTrigger = function(e, o) if o:has("player") and not e.used then e.used = true hud.fade(0, 1, 1.1, function() world.load("facility") end) end end })
		-- Radio script.
		hud.start(world, {}) hud.card("NORTH SECTOR  -  06:41") world.after(1.6, function() hud.card("") hud.fade(1, 0, 2.2) end)
		world.after(4.5, function() hud.objective("Reach Site 9") hud.say({ { "KESTREL", "Three weeks since the burn and it still smells like it.", 3.2 }, { "WREN", "Eyes up. Path runs straight to the bunker.", 2.8 } }) end)
		local met world.on("contact", function() if not met then met = true hud.say({ { "KESTREL", "Contact front! Get to cover!", 2.4 } }) end end)
		world.on("kill", function() local n = world.count("hostile") if n == 0 then hud.say({ { "WREN", "Clear. That's all of them.", 2.4 }, { "KESTREL", "Portal's open. After you.", 2.6 } }) hud.objective("Enter the bunker") elseif n == 2 then hud.say({ { "WREN", "Good hits. More of them by the door.", 2.8 } }) end end)
		world.on("down", function() hud.say({ { "KESTREL", "Three-one is down! Three-one is down!", 3 } }) world.after(2.6, function() hud.fade(0, 1, 1.4, function() world.load("forest") end) end) end)
		local air = world.fx("ash_air", { pos = p.pos + vec3(0, 3, 0) }) world.onUpdate(function() air:move(p.pos + vec3(0, 3, 0)) end)
		world.sound("forest_air", { loop = true, volume = 0.5, fade = 2 })
	end,
}
