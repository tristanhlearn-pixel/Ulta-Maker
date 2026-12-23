local G = require("gun")
return {
	params = { speed = 6.4, max = 100, damage = 26, rate = 10.5, shots = 1, pierce = 0, arc = 0, nades = 3, blast = 4.6, dashCool = 1.3 },
	start = function(self)
		local e = self.entity self.hp, self.cool, self.dashT, self.dash, self.r, self.step = self.max, 0, 0, 0, rng(3), 0
		self.gun = world.spawn({ name = "smg", model = "smg", parent = e:bone("chest"), pos = vec3(0.10, 0.06, -0.36), rot = vec3(0, 0, 0) })
		self.lamp = world.spawn({ name = "torch", parent = e, pos = vec3(0.1, 1.35, -0.45), rot = vec3(-9, 0, 0), light = { type = "spot", color = "#dfeaff", intensity = 26, range = 24, angle = 27, softness = 0.8, shadows = true } }) e:play("idle")
		-- A halo of cool light and glowing seams keep the hero readable in any crowd.
		world.spawn({ name = "halo", parent = e, pos = vec3(0, 3.0, 0.9), light = { color = "#bfe8ff", intensity = 11, range = 7.5, radius = 0.4 } })
		for _, q in { { "chest", vec3(0, 0.02, 0.135), vec3(0.05, 0.30, 0.02) }, { "chest", vec3(-0.17, 0.155, 0.0), vec3(0.09, 0.02, 0.10) }, { "chest", vec3(0.17, 0.155, 0.0), vec3(0.09, 0.02, 0.10) }, { "forearmL", vec3(0, -0.12, 0), vec3(0.10, 0.02, 0.10) }, { "forearmR", vec3(0, -0.12, 0), vec3(0.10, 0.02, 0.10) } } do world.spawn({ name = "seam", model = geo.box(q[3].x, q[3].y, q[3].z, { bevel = 0.006 }), parent = e:bone(q[1]), pos = q[2], material = "#28dcff glow=7", shadows = false }) end
	end,
	update = function(self, dt)
		if self.dead then return end
		local e = self.entity local mv = input.move() if mv:length() > 1 then mv = mv:unit() end
		self.dashT -= dt self.dash = math.max(0, self.dash - dt)
		if input.pressed("dash") and self.dashT <= 0 and mv:length() > 0.1 then self.dashT = self.dashCool self.dash = 0.17 self.dashDir = mv:unit() world.sound("dash", { volume = 0.6 }) world.fx("dash", { pos = e.pos + vec3(0, 0.9, 0), parent = e }) end
		self.v = (self.v or mv):lerp(mv * self.speed, 1 - math.exp(-14 * dt)) local v = if self.dash > 0 then self.dashDir * 27 else self.v e:walk(v, { step = 0.4 })
		local at = input.cursorOn(e.pos.y + 1.1) if at then local d = (at - e.pos):flat() if d:length() > 0.4 then self.face = d:yaw() end end if self.face then e.rot = vec3(0, dampAngle(e.rot.y, self.face, 24, dt), 0) end
		-- Legs follow the movement direction while the torso keeps aiming.
		local s = self.v:length() local m = clamp(s / self.speed, 0, 1) local rel = angleDiff(e.rot.y, (if s > 0.3 then self.v:yaw() else e.rot.y)) local back = math.abs(rel) > 100 if back then rel = angleDiff(180, rel) end rel = clamp(rel, -75, 75) * m self.twist = dampAngle(self.twist or 0, rel, 12, dt)
		e:blend({ idle = 1 - m, run = m }) e:animSpeed(if back then -1 else 1) e:turnBone("hips", vec3(0, self.twist, 0)) e:turnBone("spine", vec3(-4, -self.twist, 0))
		self.kick = damp(self.kick or 0, 0, 18, dt) self.gun.pos = vec3(0.10, 0.06, -0.36 + self.kick * 0.05)
		e:ik("handR", { target = self.gun:toWorld(vec3(0.02, -0.07, 0.12)), pole = e:toWorld(vec3(0.6, 0.8, 0.3)) }) e:ik("handL", { target = self.gun:toWorld(vec3(-0.03, -0.06, -0.14)), pole = e:toWorld(vec3(-0.5, 0.7, -0.1)) })
		self.step += s * dt if self.step > 2.1 then self.step = 0 world.sound("splash", { volume = 0.22, vary = 0.3 }) world.fx("splash", { pos = e.pos + vec3(0, 0.03, 0) }) end
		self.cool -= dt
		if input.down("fire") and self.cool <= 0 then
			self.cool = 1 / self.rate self.kick = 1 local from = self.gun:toWorld(vec3(0, 0.01, -0.42)) local aim = if at then (vec3(at.x, from.y, at.z) - from):unit() else e.forward if at and (at - e.pos):flat():length() < 1.2 then aim = e.forward end
			-- The view is from above, so height is the game's job: lift the shot to the foe nearest the aim line.
			local pick, best = nil, 8 for _, f in world.near(e.pos, 30, "foe") do local c = f.pos + vec3(0, if f.name == "seeker" then 0 else 1.0, 0) - from local off = aim:angle(c:flat()) + (if at then (f.pos - at):flat():length() * 0.4 else 0) if off < best then pick, best = c, off end end if pick then local l = pick:flat():length() aim = (aim * math.max(l, 0.5) + vec3(0, pick.y, 0)):unit() end
			for i = 1, self.shots do local off = (i - (self.shots + 1) / 2) * 5 + self.r:range(-1.6, 1.6) G.shoot(from, quat(vec3(0, off, 0)) * aim, { team = "hero", dmg = self.damage, pierce = self.pierce, arc = self.arc, color = "#7fe9ff", ignore = e, speed = 68, base = e.pos }) end
			world.fx("muzzle_blue", { pos = from, dir = aim }) world.sound("smg", { volume = 0.5, vary = 0.08 }) world.camera.shake(0.035)
		end
		if input.pressed("nade") and self.nades > 0 and at then self.nades -= 1 local from = e.pos + vec3(0, 1.5, 0) local to = e.pos + (at - e.pos):flat():unit() * math.min((at - e.pos):flat():length(), 15) local n = world.spawn({ name = "charge", model = geo.sphere(0.11):mat("#ffb02e glow=5"), pos = from, light = { color = "#ffb02e", intensity = 1.5, range = 5 } }) local t = { k = 0 } world.sound("dash", { pitch = 1.4 }) world.onUpdate(function() if not n.alive then return false end n.pos = from:lerp(to, t.k) + vec3(0, math.sin(t.k * math.pi) * 2.6, 0) end) world.tween(t, { k = 1 }, 0.55, "linear", function() if n.alive then n:destroy() G.boom(to + vec3(0, 0.4, 0), self.blast, 160) end end) end
	end,
	hurt = function(self, n, push) if self.dead or self.dash > 0 then return end self.hp -= n world.camera.shake(0.28) world.sound("hurt", { volume = 0.7, vary = 0.1 }) world.env({ chroma = 0.6 }) world.after(0.12, function() world.env({ chroma = 0.12 }) end) if self.hp <= 0 then self.dead = true self.gun:destroy() self.lamp:destroy() self.entity:ragdoll((push or vec3(0, 0, 0)) * 1.5 + vec3(0, 2, 0)) world.timeScale(0.35) world.after(1.2, function() world.timeScale(1) end) end end,
}
