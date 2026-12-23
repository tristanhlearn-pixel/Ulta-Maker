local G = require("gun")
return {
	params = { hp = 70, speed = 5 },
	start = function(self) self.r = rng(self.entity.id % 7919) self.a = self.r:range(0, 6.28) self.fire = self.r:range(1.4, 3) self.v = vec3(0, 0, 0) end,
	update = function(self, dt)
		local e, p = self.entity, world.find("player") if not p or self.gone then return end self.a += dt * 0.5
		local goal = p.pos + vec3(math.cos(self.a) * 7.5, 2.5 + math.sin(world.time * 2 + self.a * 5) * 0.3, math.sin(self.a) * 7.5) self.v = self.v:lerp((goal - e.pos) * 1.4, 1 - math.exp(-3 * dt)) if self.v:length() > self.speed then self.v = self.v:unit() * self.speed end e.pos += self.v * dt
		local d = p.pos + vec3(0, 1, 0) - e.pos local tilt = quat(vec3(0, -d:yaw(), 0)) * self.v e.rot = vec3(clamp(tilt.z * 4, -22, 22), dampAngle(e.rot.y, d:yaw(), 8, dt), clamp(-tilt.x * 4, -25, 25)) for i = 1, 4 do e:part("rotor" .. i).rot += vec3(0, 1900 * dt * (if i % 2 == 0 then 1 else -1), 0) end
		self.fire -= dt if self.fire < 0.35 and not self.warn then self.warn = true e:set("emissive", vec3(9, 3, 1)) world.sound("charge", { pos = e.pos, volume = 0.4 }) end
		if self.fire <= 0 and not p:getScript("hero").dead then self.fire = self.r:range(1.7, 3) self.warn = false local m = e:toWorld(vec3(0, 0, -0.5)) G.shoot(m, (p.pos + vec3(0, 1, 0) - m):unit(), { team = "foe", dmg = 11, speed = 13, color = "#ff5a3c", width = 0.22, fat = 0.2, life = 0.22, ignore = e }) world.sound("zap", { pos = m, volume = 0.6, pitch = 0.6 }) end
	end,
	hurt = function(self, n, push) if self.gone then return end self.hp -= n self.v += (push or vec3(0, 0, 0)) * 1.6 if self.hp <= 0 then self.gone = true local e = self.entity world.fx("explosion", { pos = e.pos, scale = 0.5 }) world.sound("explosion", { pos = e.pos, volume = 0.5, pitch = 1.5 }) world.emit("dead", e, 25, "seeker") e:untag("foe") world.shatter(e, { pieces = 9, power = 5, life = 3 }) end end,
}
