-- A practice robot that wanders about and falls apart when shot enough.
return {
	params = { hp = 100, speed = 1.6 },
	start = function(self) self.r = rng(self.entity.id % 997) self.goal = self.entity.pos end,
	update = function(self, dt)
		if self.dead then return end
		local e = self.entity
		local d = (self.goal - e.pos):flat()
		if d:length() < 0.5 then self.goal = e.pos + self.r:inCircle(8) end
		local v = d:unit() * self.speed
		e:walk(v, {})
		e:blend({ walk = 1, idle = 0 })
		e.rot = vec3(0, dampAngle(e.rot.y, v:yaw(), 5, dt), 0)
	end,
	hurt = function(self, n, dir)
		self.hp -= n
		if self.hp > 0 or self.dead then return end
		self.dead = true
		local e = self.entity
		e:untag("target")
		e:ragdoll(dir * 4 + vec3(0, 1, 0))
		world.fx("electric", { pos = e.pos + vec3(0, 1.1, 0) })
		world.sound("explosion", { pos = e.pos, volume = 0.3, pitch = 2 })
		world.after(6, function() if e.alive then world.fx("teleport", { pos = e.worldPos }) e:destroy() end end)
	end,
}
