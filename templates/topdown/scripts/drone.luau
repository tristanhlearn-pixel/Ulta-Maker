-- Floats toward the player and bursts on contact or when shot.
return {
	params = { hp = 40, speed = 3.4 },
	start = function(self) self.phase = self.entity.id % 10 self.vel = vec3(0, 0, 0) end,
	update = function(self, dt)
		local e, hero = self.entity, world.find("player")
		if not hero then return end
		local d = (hero.pos - e.pos):flat()
		local push = vec3(0, 0, 0)
		-- Keep a little apart from the others.
		for _, o in world.near(e.pos, 1.3, "enemy") do if o ~= e then push += (e.pos - o.pos):flat() end end
		self.vel = damp(self.vel, d:unit() * self.speed + push * 2, 3, dt)
		e.pos = vec3(e.pos.x, 1.1 + math.sin(world.time * 2.4 + self.phase) * 0.12, e.pos.z) + self.vel * dt
		e.rot = vec3(0, dampAngle(e.rot.y, d:yaw(), 6, dt), 0)
		if d:length() < 0.8 then hero:send("hurt", 10) self:die() end
	end,
	hurt = function(self, n) self.hp -= n if self.hp <= 0 then self:die() world.emit("kill") end end,
	die = function(self)
		if self.dead then return end
		self.dead = true
		world.fx("explosion", { pos = self.entity.pos, scale = 0.35 })
		world.sound("explosion", { pos = self.entity.pos, volume = 0.35, pitch = 1.8 })
		self.entity:destroy()
	end,
}
