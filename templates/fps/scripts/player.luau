-- First person: walking, sprinting, jumping, and a blaster with bolts, sparks and a hit marker.
return {
	params = { speed = 5, damage = 34, rate = 0.13 },
	start = function(self)
		input.grab(true)
		world.camera.rig = world.rigs.first(self.entity, { height = 1.65 })
		world.camera.lens({ fov = 72, near = 0.02 })
		self.gun = world.spawn({ name = "gun", model = "blaster", parent = world.camera, pos = vec3(0.19, -0.17, -0.4), scale = vec3(0.8, 0.8, 0.8), shadows = false })
		self.kick, self.cool, self.sway, self.mark = 0, 0, vec3(0, 0, 0), 0
		world.ui.set("hud", {
			{ left = "50%", top = "50%", width = 5, height = 5, margin = -2.5, radius = 3, bg = "#ffffffd0" },
			{ id = "mark", left = "50%", top = "50%", width = 26, height = 26, margin = -13, radius = 13, border = 2, borderColor = "#ff8a3d", visible = false },
			{ id = "left", left = 36, bottom = 30, text = "", size = 26, font = "title", shadow = true },
		})
	end,
	update = function(self, dt)
		local e, cam = self.entity, world.camera
		local move = input.move()
		self.ground = e:walk(quat(vec3(0, cam.yaw or 0, 0)) * move * self.speed * (if input.down("sprint") then 1.6 else 1), { jump = if input.pressed("jump") and self.ground then 6.5 else nil })

		-- The gun trails the view a little, bobs with each step and kicks back when fired.
		local look = input.look()
		self.sway = damp(self.sway, vec3(-look.x, look.y, 0) * 0.0016, 10, dt)
		self.kick = damp(self.kick, 0, 13, dt)
		local step = world.time * (if input.down("sprint") then 13 else 9)
		local bob = vec3(math.sin(step * 0.5) * 0.008, math.abs(math.cos(step * 0.5)) * 0.007, 0) * move:length()
		self.gun.pos = vec3(0.19, -0.17, -0.4 + self.kick * 0.06) + bob + self.sway
		self.gun.rot = vec3(self.kick * 6, 0, -self.sway.x * 260)

		self.cool -= dt
		if input.down("fire") and self.cool <= 0 then self.cool = self.rate self:shoot() end
		self.mark -= dt
		world.ui.update("hud", "mark", { visible = self.mark > 0 })
		world.ui.update("hud", "left", { text = `TARGETS  {world.count("target")}` })
	end,
	shoot = function(self)
		local cam = world.camera
		self.kick = 1
		world.sound("shot", { volume = 0.55, pitch = 1.5, vary = 0.08 })
		cam.shake(0.06)
		local from, dir = self.gun:toWorld(vec3(0, 0.042, -0.44)), cam.quat.forward
		local h = world.ray(cam.pos, dir, 200, { ignore = self.entity })
		local to = if h then h.pos else cam.pos + dir * 80
		-- The bolt: a glowing rod that crosses the room in a blink.
		local bolt = world.spawn({ name = "bolt", model = geo.capsule(0.012, 0.5):rotate(vec3(90, 0, 0)), material = "#7fe6ff glow=9", pos = from, shadows = false })
		bolt:lookAt(to)
		world.tween(bolt, { pos = to }, math.clamp((to - from):length() / 160, 0.02, 0.4), "linear", function()
			bolt:destroy()
			if h then world.fx("sparks", { pos = to, dir = h.normal, scale = 0.6 }) end
		end)
		world.spawn({ name = "flash", pos = from, light = { color = "#7fe6ff", intensity = 3, range = 6 } }):script({ start = function(s) world.after(0.05, function() s.entity:destroy() end) end })
		if h and h.entity and h.entity:has("target") then
			self.mark = 0.1
			h.entity:send("hurt", self.damage, dir)
			world.sound("hit", { volume = 0.5 })
		end
	end,
}
