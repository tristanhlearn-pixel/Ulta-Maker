-- Rushers: spread around the player, lunge when close, burst into sparks when put down.
return {
	params = { hp = 52, speed = 4.3 },
	start = function(self) local e = self.entity self.r = rng(e.id % 9973) self.speed *= self.r:range(0.8, 1.25) self.hit = 0 self.push = vec3(0, 0, 0) self.agent = world.grid and world.grid:agent({ avoid = "foe", arrive = 0.6, repath = 0.5 }) e:play("run") e:animSpeed(self.speed / 5) for _, x in { -0.031, 0.031 } do world.spawn({ name = "eye", model = geo.sphere(0.014), material = "#ff2038 glow=14", parent = e:bone("head"), pos = vec3(x, 0.083, -0.092), shadows = false }) end world.spawn({ name = "core", model = geo.sphere(0.07), material = "#ff2446 glow=8", parent = e:bone("chest"), pos = vec3(0, 0.05, -0.10), shadows = false }) end,
	update = function(self, dt)
		local e, p = self.entity, world.find("player") if self.gone or not p then return end local h = p:getScript("hero") local d = (p.pos - e.pos):flat() local dist = d:length() self.hit -= dt
		local dir = if dist < 4 or not self.agent then d:unit() else self.agent:step(e, p.pos, dt) if h.dead then dir = vec3(0, 0, 0) end
		if dist < 1.25 and self.hit <= 0 and not h.dead then self.hit = 0.75 e:play("punch", { layer = "hit", mask = { "chest" }, loop = false, restart = true, speed = 1.6 }) world.after(0.16, function() if e.alive and not self.gone and p.pos:dist(e.pos) < 1.7 then h:hurt(8, d:unit()) end end) end
		self.push = self.push * math.exp(-9 * dt) e:walk(dir * (if dist < 0.9 then 0 else self.speed) + self.push, { step = 0.4 }) if d:length() > 0.1 then e.rot = vec3(0, dampAngle(e.rot.y, (if dist < 4 then d else dir + e.forward * 0.01):yaw(), 10, dt), 0) end
	end,
	onExplosion = function(self, pos, power) end,
	hurt = function(self, n, push) if self.gone then return end self.hp -= n self.push += (push or vec3(0, 0, 0)) local e = self.entity if self.hp <= 0 then self.gone = true e:untag("foe") world.fx("burst", { pos = e.pos + vec3(0, 1, 0) }) world.sound("glitch", { pos = e.pos, volume = 0.6, vary = 0.25 }) world.emit("dead", e, 10, "husk") e:ragdoll((push or vec3(0, 0, 0)):unit() * 7 + vec3(0, 2.4, 0)) world.after(3.5, function() if e.alive then e:destroy() end end) end end,
}
