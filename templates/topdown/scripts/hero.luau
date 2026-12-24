-- Move with WASD, face the cursor, hold the mouse to fire. Drones come in waves.
return {
	params = { speed = 5.5, hp = 100 },
	start = function(self)
		self.cool, self.kills, self.wave = 0, 0, 0
		self.r = rng(5)
		world.ui.set("hud", {
			{ id = "hp", left = 36, bottom = 34, width = 300, height = 12, radius = 6, bg = "#00000088", value = 1, fill = "#58dcff" },
			{ id = "kills", right = 36, top = 26, text = "0", size = 46, font = "title", shadow = true },
			{ id = "note", left = 0, width = "100%", top = "18%", text = "", size = 52, font = "title", textAlign = "center", shadow = true },
		})
		world.on("kill", function() self.kills += 1 world.ui.update("hud", "kills", { text = tostring(self.kills) }) end)
	end,
	update = function(self, dt)
		local e = self.entity
		if self.dead then return end
		local move = input.move() * self.speed
		e:walk(move, {})
		local at = input.cursorOn(e.pos.y + 1)
		if at then e.rot = vec3(0, dampAngle(e.rot.y, (at - e.pos):flat():yaw(), 18, dt), 0) end
		local m = clamp(move:length() / self.speed, 0, 1)
		e:blend({ idle = 1 - m, run = m })
		self.cool -= dt
		if input.down("fire") and self.cool <= 0 then self.cool = 0.12 self:shoot() end
		if world.count("enemy") == 0 then self:nextWave() end
	end,
	nextWave = function(self)
		self.wave += 1
		world.ui.update("hud", "note", { text = `WAVE {self.wave}` })
		world.after(1.6, function() world.ui.update("hud", "note", { text = "" }) end)
		for i = 1, 3 + self.wave * 2 do
			local a = self.r:range(0, math.pi * 2)
			local at = self.entity.pos:flat() + vec3(math.cos(a), 0, math.sin(a)) * self.r:range(13, 18) + vec3(0, 1.1, 0)
			world.fx("teleport", { pos = at - vec3(0, 1, 0) })
			world.spawn("drone", { name = "drone", pos = at })
		end
	end,
	shoot = function(self)
		local e = self.entity
		local from = e.pos + vec3(0, 1.15, 0) + e.forward * 0.6
		world.sound("shot", { pos = from, volume = 0.5, pitch = 1.5, vary = 0.1 })
		world.camera.shake(0.05)
		local h = world.ray(from, e.forward, 60, { ignore = e })
		local to = if h then h.pos else from + e.forward * 60
		local b = world.spawn({ name = "bolt", pos = from, light = { color = "#7fe6ff", intensity = 1, range = 4 } })
		world.trail(b, { width = 0.09, endWidth = 0.02, life = 0.14, color = "#7fe6ff" })
		world.tween(b, { pos = to }, (to - from):length() / 90, "linear", function()
			b:destroy()
			if h then world.fx("sparks", { pos = to, dir = h.normal, scale = 0.6 }) end
			if h and h.entity and h.entity.alive and h.entity:has("enemy") then h.entity:send("hurt", 20) world.sound("hit", { volume = 0.4 }) end
		end)
	end,
	hurt = function(self, n)
		if self.dead then return end
		self.hp -= n
		world.camera.shake(0.4)
		world.ui.update("hud", "hp", { value = self.hp / 100 })
		if self.hp > 0 then return end
		self.dead = true
		self.entity:ragdoll(vec3(0, 2, 0))
		world.ui.update("hud", "note", { text = "DESTROYED" })
		world.after(3, function() world.load(world.scene()) end)
	end,
}
