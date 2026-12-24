-- Everything in the library side by side: walk along with WASD. Materials on the left and right, effects at the end.
local mats = { "glass", "glass_frosted", "ice", "marble", "concrete", "painted_metal", "carpaint", "chrome", "gold", "brushed_metal", "scifi_panel", "prototype", "snow_cover", "rock", "lava", "plasma", "neon", "hologram", "forcefield", "dissolve", "cloak", "toon", "leather", "water_stylized" }
local loops = { "campfire", "smoke", "steam", "electric", "magic", "poison", "fireflies", "embers" }
local bursts = { "explosion", "lightning_strike", "shockwave", "teleport", "heal", "fireworks", "confetti", "sparks", "splash", "pickup" }
return {
	env = { gi = false, sky = "painted", top = "#0b1020", horizon = "#27314a", ground = "#15171c", sunElevation = 40, sunAzimuth = 60, sun = 0.25, sunColor = "#c8d4ff", clouds = 0.2, stars = 0.6, ambient = 2.2, bloom = 0.22, exposure = 0.7, fog = 0.004, fogColor = "#1a2233" },
	build = function(world)
		local V = vec3
		world.spawn({ name = "floor", model = geo.box(26, 0.4, 72), pos = V(0, -0.2, -26), material = "concrete", set = { tint = "#6a7079" }, body = "static" })
		local function sign(text, pos, rot)
			local n = "sign_" .. text
			world.texture(n, { size = { 512, 96 }, clamp = true, text = { label = { text = string.upper(string.gsub(text, "_", " ")), res = { 512, 96 }, size = 0.72 } }, code = [[ let k = label(uv).x; s.albedo = vec3<f32>(k); s.alpha = k; s.emissive = vec3<f32>(k); ]] })
			world.material(n, { texture = n, blend = "alpha", unlit = true, side = "double" })
			world.spawn({ name = "sign", model = geo.plane(1.9, 0.36):uv("fit"):rotate(V(90, 0, 0)), material = n, pos = pos, rot = rot, shadows = false })
		end
		for i, m in mats do
			local side = if i % 2 == 1 then -1 else 1
			local z = 2 - math.floor((i - 1) / 2) * 3.4
			local at = V(side * 4.6, 0, z)
			world.spawn({ name = "stand", model = geo.cylinder(0.72, 0.9, { bevel = 0.05, segs = 48 }):masks(), pos = at + V(0, 0.45, 0), material = "scifi_panel", set = { scale = 0.8, accents = 0, base = "#8a929b" }, body = "static" })
			world.spawn({ name = m, model = geo.sphere(0.55, { segs = 64 }):masks(), pos = at + V(0, 1.55, 0), material = m, script = { update = function(s, dt) s.entity.rot += V(0, 14 * dt, 0) end } })
			-- Something to see through the clear ones, and a lamp for the others.
			world.spawn({ name = "back", model = geo.box(0.12, 3, 2.6, { bevel = 0.02 }), pos = at + V(side * 1.6, 1.5, 0), material = "painted_metal", set = { paint = if i % 4 < 2 then "#59402c" else "#2c4459", rust = 0.1 }, body = "static" })
			world.spawn({ name = "lamp", model = geo.box(0.5, 0.05, 0.1), pos = at + V(-side * 0.6, 3.6, 0), material = "#fff0d8 glow=5", children = { { name = "bulb", rot = V(-90, 0, 0), light = { type = "spot", color = "#ffe6c4", intensity = 34, range = 8, angle = 60, softness = 0.7 } } } })
			sign(m, at + V(-side * 0.2, 0.42, 0.98), V(-24, -side * 24, 0))
		end
		for i, f in loops do
			local at = V((i - 4.5) * 2.7, 0, -44)
			world.spawn({ name = "pad", model = geo.cylinder(1, 0.08, { bevel = 0.02, segs = 48 }), pos = at + V(0, 0.04, 0), material = "droid_frame" })
			world.fx(f, { pos = at + V(0, 0.12, 0), scale = if f == "fireflies" or f == "embers" then 0.3 else 0.8 })
			sign(f, at + V(0, 0.3, 1.1), V(-20, 0, 0))
		end
		-- One burst after another on the last stage.
		local n = 0
		world.every(2.4, function() n += 1 world.fx(bursts[n % #bursts + 1], { pos = V(0, 0.2, -54), dir = V(0, 1, 0) }) end)
		local hero = world.spawn("droid", { name = "player", pos = V(0, 0.1, 7), body = "character", script = "visitor" })
		world.camera.rig = world.rigs.third(hero, { distance = 4.4, height = 1.55, shoulder = 0.6 })
		input.grab(true)
	end,
}
