-- Pack hunter: roams, notices, circles at a distance, and takes turns to rush in.
return {
	params = { hp = 90, home = vec3(0, 0, 0), roam = 30 },
	start = function(self) local e = self.entity self.r = rng(e.id % 9973 + 3) self.state, self.t, self.v, self.a, self.cool = "roam", 0, vec3(0, 0, 0), self.r:range(0, 6.28), self.r:range(1, 3) self.goal = e.pos self.scl = self.r:range(0.92, 1.14) e.scale = vec3(1, 1, 1) * self.scl e:tag("wolf") e:play("wolf_idle") end,
	update = function(self, dt)
		if self.gone then return end local e, p = self.entity, world.find("player") if not p then return end local pl = p:getScript("wanderer") local d = (p.pos - e.pos):flat() local dist = d:length() self.t -= dt self.cool -= dt local want, face = vec3(0, 0, 0), nil
		if self.state == "roam" then if self.t <= 0 then self.t = self.r:range(3, 8) self.goal = self.home + self.r:inCircle(self.roam) end local g = (self.goal - e.pos):flat() if g:length() > 1 then want = g:unit() * 1.5 end
			if dist < (if input.down("crouch") then 16 else 34) and not pl.dead then self.state = "stalk" world.emit("howl") world.sound("howl", { pos = e.pos, volume = 0.8, vary = 0.12 }) for _, w in world.near(e.pos, 45, "wolf") do local s = w:getScript("wolf") if s.state == "roam" then s.state = "stalk" end end end
		elseif self.state == "stalk" then self.a += dt * 0.5 local q = p.pos + vec3(math.cos(self.a), 0, math.sin(self.a)) * 6.5 - e.pos want = q:flat() local l = want:length() want = if l > 0.5 then want:unit() * clamp(l * 1.4, 1.5, 8.5) else vec3(0, 0, 0) if dist < 11 then face = d end
			-- Only one wolf commits at a time, so fights stay readable.
			if self.cool <= 0 and dist < 10 and world.time > (world.nextBite or 0) then world.nextBite = world.time + 1.1 self.state, self.t = "rush", 1.3 world.sound("growl", { pos = e.pos, volume = 0.7, vary = 0.15 }) end if dist > 75 or pl.dead then self.state = "roam" end
		elseif self.state == "rush" then want = d:unit() * 10.5 if dist < 1.75 then self.state, self.t = "bite", 0.55 e:play("wolf_bite", { layer = "bite", mask = "chest", loop = false, restart = true, fade = 0.05 }) elseif self.t <= 0 then self.state = "stalk" self.cool = 1 end
		elseif self.state == "bite" then want = d:unit() * 2.5 face = d if self.t <= 0 then self.state = "back" self.t = 0.8 self.cool = self.r:range(1.4, 3) end
		else want = d:unit() * -5 if self.t <= 0 then self.state = "stalk" end end
		for _, w in world.near(e.pos, 1.6, "wolf") do if w ~= e then want += (e.pos - w.pos):flat():unit() * 2 end end
		self.v = self.v:lerp(want, 1 - math.exp(-6 * dt)) e:walk(self.v, { slope = 55, step = 0.5 }) local s = self.v:flat():length() local dir = face or self.v if dir:flat():length() > 0.2 then e.rot = vec3(0, dampAngle(e.rot.y, dir:flat():yaw(), 8, dt), 0) end local w, r = clamp(s / 1.4, 0, 1), smoothstep(2.6, 5, s) e:blend({ wolf_idle = 1 - w, wolf_walk = w * (1 - r), wolf_run = w * r })
	end,
	onAnim = function(self, ev) if ev == "bite" and not self.gone then local e, p = self.entity, world.find("player") if p and p.pos:dist(e.pos) < 2.2 then p:send("hurt", 13, (p.pos - e.pos):flat():unit()) end end end,
	hurt = function(self, n, dir) if self.gone then return end self.hp -= n self.v = dir * 7 self.state, self.t = "back", 0.45 world.sound("yelp", { pos = self.entity.pos, volume = 0.6, vary = 0.2 }) if self.state == "roam" then self.state = "stalk" end if self.hp <= 0 then self.gone = true self.entity:untag("wolf") self.entity:ragdoll(dir * 5 + vec3(0, 2, 0)) world.emit("wolfdown") world.after(18, function() if self.entity.alive then self.entity:destroy() end end) end end,
}
